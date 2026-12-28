//! Portable audio playback engine: Symphonia + `podlist-audio` DSP + WSOLA + `cpal`
//! output + sleep timer + chapter tracking + OS media controls.

mod seek_trace;
mod worker;

use super::decoder::DecoderError;
use super::demux::Clock;
use super::speech;
use super::stream::{AudioInput, Loaded, StreamControl, StreamReader, StreamRequest};
use super::timeline::{SourceSpan, Timeline};
use crate::domain::types::{Chapter, ResolvedAudioSettings};
use crate::platform::{MediaControls, NoopMediaControls, NowPlayingMetadata};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};
use worker::{Opening, Outcome, Worker};

/// What the sleep timer waits for. In [`PlaybackSnapshot::sleep`],
/// `AfterSeconds` carries the seconds left rather than the seconds asked for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SleepMode {
    AfterSeconds(f64),
    /// Pause where the next Chapter starts. Asked for in the last Chapter, or
    /// in an Episode without Chapters, it becomes `EpisodeEnd`, as on the web.
    ChapterEnd,
    EpisodeEnd,
}

/// Where the Chapter playing at `position` ends: the next Chapter's start, or
/// `None` in the last Chapter. Uses the same half-second lead as the chapter
/// line, so the Chapter shown is the Chapter that ends.
pub fn chapter_end(chapters: &[Chapter], position: f64) -> Option<f64> {
    chapters
        .iter()
        .map(|c| c.start)
        .filter(|&start| start > position + 0.5)
        .min_by(f64::total_cmp)
}

/// The worker's sleep timer: a deadline, a Chapter boundary, or the end of
/// the Episode, never more than one at a time.
#[derive(Debug, Default)]
struct SleepTimer {
    deadline: Option<Instant>,
    chapter_end: Option<f64>,
    episode_end: bool,
}

impl SleepTimer {
    fn set(&mut self, mode: Option<SleepMode>, chapters: &[Chapter], position: f64) {
        *self = Self::default();
        match mode {
            None => {}
            Some(SleepMode::AfterSeconds(secs)) => {
                self.deadline = Some(Instant::now() + Duration::from_secs_f64(secs.max(1.0)));
            }
            Some(SleepMode::ChapterEnd) => self.retarget(chapters, position, true),
            Some(SleepMode::EpisodeEnd) => self.episode_end = true,
        }
    }

    /// After a seek or a new Episode, "end of this Chapter" means the
    /// Chapter now playing.
    fn retarget(&mut self, chapters: &[Chapter], position: f64, force: bool) {
        if !force && self.chapter_end.is_none() {
            return;
        }
        self.chapter_end = chapter_end(chapters, position);
        self.episode_end = self.chapter_end.is_none();
    }

    fn active(&self) -> bool {
        self.deadline.is_some() || self.chapter_end.is_some() || self.episode_end
    }

    fn mode(&self, now: Instant) -> Option<SleepMode> {
        if let Some(deadline) = self.deadline {
            Some(SleepMode::AfterSeconds(
                deadline.saturating_duration_since(now).as_secs_f64(),
            ))
        } else if self.chapter_end.is_some() {
            Some(SleepMode::ChapterEnd)
        } else if self.episode_end {
            Some(SleepMode::EpisodeEnd)
        } else {
            None
        }
    }

    fn show(&self, snapshot: &mut PlaybackSnapshot) {
        snapshot.sleep_active = self.active();
        snapshot.sleep = self.mode(Instant::now());
    }
}

#[derive(Debug, Clone)]
pub struct AudioTrack {
    pub episode_id: String,
    pub playlist_id: String,
    pub title: String,
    pub podcast: String,
    pub artwork_url: String,
    pub input: AudioInput,
    pub start_position: f64,
    pub duration_hint: Option<f64>,
    pub speed: f64,
    pub skip_outro: f64,
    pub audio_settings: ResolvedAudioSettings,
    pub chapters: Vec<Chapter>,
    pub autoplay: bool,
}

#[derive(Debug, Clone)]
pub enum PlaybackCommand {
    Load(Box<AudioTrack>),
    /// Go on from this copy of the loaded audio. It is neither a load nor a seek: what is
    /// decoded already is still heard, and the copy follows it.
    SwitchInput(AudioInput),
    Play,
    Pause,
    Toggle,
    Seek(f64),
    Skip(f64),
    SetSpeed(f64),
    SetSkipOutro(f64),
    /// The loaded Episode's, found after it was loaded.
    SetChapters(Vec<Chapter>),
    SetAudioSettings(ResolvedAudioSettings),
    SetSleep(Option<SleepMode>),
    JumpChapter(usize),
    Stop,
    Shutdown,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlaybackSnapshot {
    pub episode_id: String,
    pub playlist_id: String,
    pub title: String,
    pub podcast: String,
    pub artwork_url: String,
    pub playing: bool,
    pub buffering: bool,
    pub position: f64,
    pub duration: f64,
    /// `position` is a guess: the listener went somewhere in a file that doesn't say
    /// where that is. It counts on from there, as far off as the guess was.
    pub position_approximate: bool,
    /// `duration` is one too, because not all of such a file was counted.
    pub duration_approximate: bool,
    /// How much is left isn't exact. Nothing may count as Played by it.
    pub remaining_approximate: bool,
    pub speed: f64,
    pub sleep_active: bool,
    /// The sleep timer's mode, with the seconds left for a timed sleep.
    pub sleep: Option<SleepMode>,
    pub chapters: Vec<Chapter>,
    pub error: String,
    /// Where speech began after a pause lately, in source time, up to a little
    /// ahead of the Position.
    pub speech: Vec<f64>,
    /// The last command taken before this, as numbered by [`PlaybackEngine::send`].
    /// It tells apart loads of the same Episode and seeks to the same Position.
    pub command: u64,
}

impl Default for PlaybackSnapshot {
    fn default() -> Self {
        Self {
            episode_id: String::new(),
            playlist_id: String::new(),
            title: String::new(),
            podcast: String::new(),
            artwork_url: String::new(),
            playing: false,
            buffering: false,
            position: 0.0,
            duration: 0.0,
            position_approximate: false,
            duration_approximate: false,
            remaining_approximate: false,
            speed: 1.0,
            sleep_active: false,
            sleep: None,
            chapters: Vec::new(),
            error: String::new(),
            speech: Vec::new(),
            command: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PlaybackEvent {
    Snapshot(PlaybackSnapshot),
    TrackEnded {
        episode_id: String,
        playlist_id: String,
        sleep_at_end: bool,
        /// As [`PlaybackSnapshot::command`].
        command: u64,
    },
}

/// Least audio queued ahead of the output. The worker wakes every 15 to 23 ms,
/// and took up to 34 ms on a Mac with 17 times more work than cores.
const LEAST_AHEAD: Duration = Duration::from_millis(80);
/// Most audio queued ahead, for input that can keep the worker waiting.
const MOST_AHEAD: Duration = Duration::from_millis(500);
/// How long one slow refill keeps the queue longer.
const STALL_MEMORY: Duration = Duration::from_secs(30);
/// A stream with less than this loaded can soon keep the decoder waiting. It
/// is 3 seconds at 320 kbps, and loading ahead normally keeps over 1 MiB.
const STREAM_MARGIN: u64 = 128 * 1024;
/// How often to ask a stream how much it has loaded.
const STREAM_CHECK: Duration = Duration::from_millis(250);

/// Where the decoder's bytes come from, for how long a read can take.
enum Supply {
    Local,
    Stream(StreamControl),
    /// Fetched only when the decoder gets there.
    Unbuffered,
}

impl Supply {
    fn of(input: &AudioInput) -> Self {
        match input {
            AudioInput::LocalFile { .. } | AudioInput::Memory { .. } => Self::Local,
            AudioInput::Stream { request, .. } => Self::Stream(request.control()),
            AudioInput::RemoteUrl { .. } => Self::Unbuffered,
        }
    }
}

/// How far ahead of the output to queue. Queued audio has its speed already, so
/// a new speed is heard only after it. The queue is therefore as short as the
/// worker's own pace and the input allow. A shorter target never drops audio.
struct Lead {
    supply: Supply,
    /// Whether the input can keep the decoder waiting, and when that was asked.
    exposed: bool,
    checked: Option<Instant>,
    /// The worker's last chance to refill, unless it had no reason to since.
    refilled: Option<Instant>,
    /// The longest recent time between two chances, and when it was.
    slowest: Duration,
    slowest_at: Option<Instant>,
}

impl Lead {
    fn new(supply: Supply) -> Self {
        Self {
            supply,
            exposed: true,
            checked: None,
            refilled: None,
            slowest: Duration::ZERO,
            slowest_at: None,
        }
    }

    /// Playback was paused or moved, so the time until the next refill says
    /// nothing about the worker's pace.
    fn interrupt(&mut self) {
        self.refilled = None;
    }

    /// Audio came, or could have been asked for.
    fn refilled(&mut self, now: Instant) {
        if let Some(last) = self.refilled.replace(now) {
            let gap = now.saturating_duration_since(last);
            let forgotten = self
                .slowest_at
                .is_none_or(|at| now.saturating_duration_since(at) >= STALL_MEMORY);
            if gap >= self.slowest || forgotten {
                self.slowest = gap;
                self.slowest_at = Some(now);
            }
        }
    }

    /// Frames to have queued now, when the output asks for up to `request` at
    /// a time.
    fn frames(&mut self, now: Instant, rate: u32, request: usize) -> usize {
        self.refilled(now);
        if self
            .checked
            .is_none_or(|at| now.saturating_duration_since(at) >= STREAM_CHECK)
        {
            self.checked = Some(now);
            self.exposed = match &self.supply {
                Supply::Local => false,
                Supply::Stream(control) => can_run_dry(control.loaded()),
                Supply::Unbuffered => true,
            };
        }
        let ahead = if self.exposed {
            MOST_AHEAD
        } else {
            (self.slowest * 2).clamp(LEAST_AHEAD, MOST_AHEAD)
        };
        (ahead.as_secs_f64() * rate as f64).ceil() as usize + request
    }
}

/// Whether a stream may soon keep the decoder waiting for its host.
fn can_run_dry(loaded: Option<Loaded>) -> bool {
    loaded.is_none_or(|l| l.waiting || l.ahead < STREAM_MARGIN)
}

struct SharedAudioBuffer {
    trace: seek_trace::Trace,
    samples: VecDeque<f32>,
    /// Source time of `samples`, so the Position is the audio being heard.
    timeline: Timeline,
    /// Play nothing from this source time on: the end of the Chapter to sleep
    /// at, or the start of the outro. The worker stops once playback gets there.
    stop_at: Option<f64>,
    /// The most frames the output device asked for at once.
    request: usize,
    playing: bool,
    last_render: Instant,
    error: Option<cpal::StreamError>,
}

impl SharedAudioBuffer {
    /// Drop queued audio and continue from `position`.
    fn restart(&mut self, position: f64) {
        self.trace.cancel();
        self.samples.clear();
        self.timeline.reset(position);
    }

    fn append(&mut self, samples: &[f32], spans: &[SourceSpan]) {
        if !samples.is_empty()
            && let Some(pending) = &mut self.trace.pending
        {
            pending.first_pcm.get_or_insert_with(Instant::now);
        }
        self.samples.extend(samples);
        for &span in spans {
            self.timeline.push(span);
        }
    }

    /// How many of `wanted` frames may play now. The Position moves past them.
    fn advance(&mut self, wanted: usize) -> usize {
        let mut frames = wanted.min(self.samples.len() / 2);
        if let Some(at) = self.stop_at {
            frames = self.timeline.frames_before(at, frames);
        }
        self.timeline.take(frames as f64, |_| {});
        frames
    }

    /// Fill one request of the output device.
    fn render(&mut self, data: &mut [f32], channels: usize, rate: u32, predicted: Option<Instant>) {
        self.last_render = Instant::now();
        let wanted = data.len() / channels;
        // Asked for while paused too, so the size is known before playback.
        self.request = self.request.max(wanted);
        if !self.playing {
            data.fill(0.0);
            return;
        }
        let start = self.timeline.position();
        let ready = self.advance(wanted);
        if ready > 0 {
            self.trace.supplied(
                start,
                self.last_render,
                "device",
                predicted.map(|at| at.saturating_duration_since(self.last_render)),
            );
        }
        for (i, frame) in data.chunks_mut(channels).enumerate() {
            if i >= ready {
                frame.fill(0.0);
                continue;
            }
            let l = self.samples.pop_front().unwrap_or(0.0);
            let r = self.samples.pop_front().unwrap_or(l);
            frame[0] = l;
            if channels > 1 {
                frame[1] = r;
            }
            for extra in frame.iter_mut().skip(2) {
                *extra = 0.0;
            }
        }
        self.trace
            .rendered(&data[..ready * channels], channels, rate, predicted);
    }
}

/// Handle to the dedicated playback worker thread.
#[derive(Clone)]
pub struct PlaybackEngine {
    line: Arc<Line>,
}

/// To the worker, shared by every handle to it.
struct Line {
    messages: Sender<Message>,
    /// The last number given out.
    sent: Mutex<u64>,
}

impl Drop for Line {
    fn drop(&mut self) {
        let _ = self.messages.send(Message::Closed);
    }
}

impl PlaybackEngine {
    pub fn spawn(
        muted: bool,
        media_controls: Arc<dyn MediaControls>,
    ) -> (Self, async_channel::Receiver<PlaybackEvent>) {
        let (messages, inbox) = channel();
        let (evt_tx, evt_rx) = async_channel::unbounded();

        let _ = thread::Builder::new()
            .name("podlist-playback".into())
            .spawn({
                let sender = messages.clone();
                move || Player::new(inbox, sender, evt_tx, muted, media_controls).run()
            });

        let engine = Self {
            line: Arc::new(Line {
                messages,
                sent: Mutex::default(),
            }),
        };
        (engine, evt_rx)
    }

    pub fn spawn_headless(muted: bool) -> (Self, async_channel::Receiver<PlaybackEvent>) {
        Self::spawn(muted, Arc::new(NoopMediaControls))
    }

    /// Queue a command and return its number. Numbers start at 1 and rise in the
    /// order the worker takes the commands. An event carries the number of the
    /// last one taken, so a lower number means it was said before this command.
    pub fn send(&self, cmd: PlaybackCommand) -> u64 {
        let sent_at = Instant::now();
        // Held while queueing: two handles must not swap number and place.
        let mut sent = self
            .line
            .sent
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *sent += 1;
        let _ = self
            .line
            .messages
            .send(Message::Command(*sent, cmd, sent_at));
        *sent
    }
}

/// Some devices stop requesting audio on disconnect without reporting an error.
const OUTPUT_TIMEOUT: Duration = Duration::from_secs(5);

struct OutputHandle {
    /// Only an explicitly muted engine uses the virtual clock. Resolve the
    /// default device again on retry, since the listener may have replaced it.
    device: Option<fn() -> Option<cpal::Device>>,
    stream: Option<cpal::Stream>,
    sample_rate: u32,
    shared: Arc<Mutex<SharedAudioBuffer>>,
}

impl OutputHandle {
    fn new(muted: bool) -> Self {
        Self {
            device: if muted {
                None
            } else {
                Some(|| cpal::default_host().default_output_device())
            },
            stream: None,
            sample_rate: 48_000,
            shared: Arc::new(Mutex::new(SharedAudioBuffer {
                samples: VecDeque::with_capacity(48_000 * 4),
                timeline: Timeline::default(),
                trace: Default::default(),
                stop_at: None,
                request: 0,
                playing: false,
                last_render: Instant::now(),
                error: None,
            })),
        }
    }

    fn start(&mut self) -> Result<(), String> {
        let Some(device) = self.device.filter(|_| self.stream.is_none()) else {
            return Ok(());
        };
        let device = device().ok_or("No audio output device available")?;
        let config = device.default_output_config().map_err(|e| e.to_string())?;
        let channels = config.channels().max(1) as usize;
        let sample_rate = config.sample_rate().0;
        {
            let mut buffer = self.shared.lock().unwrap_or_else(PoisonError::into_inner);
            buffer.request = 0;
            buffer.error = None;
            buffer.last_render = Instant::now();
        }
        let buffer = self.shared.clone();
        let errors = self.shared.clone();
        let stream = device
            .build_output_stream(
                &config.into(),
                move |data: &mut [f32], info| {
                    let callback = Instant::now();
                    let Ok(mut state) = buffer.lock() else {
                        data.fill(0.0);
                        return;
                    };
                    let at = info.timestamp();
                    let predicted = at
                        .playback
                        .duration_since(&at.callback)
                        .and_then(|d| callback.checked_add(d));
                    state.render(data, channels, sample_rate, predicted);
                },
                move |error| {
                    errors.lock().unwrap_or_else(PoisonError::into_inner).error = Some(error);
                },
                None,
            )
            .map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        self.sample_rate = sample_rate;
        self.stream = Some(stream);
        Ok(())
    }
}

enum Message {
    Command(u64, PlaybackCommand, Instant),
    /// From the numbered worker, which may not be the current one any more.
    Worker(u64, Outcome),
    /// Every handle to the engine is gone.
    Closed,
}

/// Silence or a seek this long is shown as buffering. Shorter waits are normal.
const BUFFERING_AFTER: Duration = Duration::from_millis(100);
/// A worker that got no further for this long may be waiting for its host. A seek
/// then opens the stream again instead of waiting too.
const STUCK_AFTER: Duration = Duration::from_millis(150);
/// How often that doubles while no audio comes. Seeks in a row must not keep a slow host
/// from ever answering, nor ask a silent one again each time.
const MOST_DOUBLINGS: u32 = 3;
/// Most threads that earlier workers left behind before a seek opens another. They end
/// at once, except while they look up a host or connect to it.
const MOST_LEFT_BEHIND: usize = 3;
/// How long commands wait for a load or seek in audio on this device, which no host can
/// hold up. Every one of them is then answered by an event of its own, in order.
const LOCAL_PATIENCE: Duration = Duration::from_secs(1);
/// How far a duration may be off and still count as the end.
const END_SLACK: f64 = 1.0;
const GONE: &str = "Audio changed on its host and no longer reaches this position. \
                    Seek to an earlier position to continue";

/// What is loaded, for opening it again.
struct Source {
    input: AudioInput,
    /// Every opening of `input`, when that comes from a host.
    stream: Option<StreamRequest>,
    settings: ResolvedAudioSettings,
}

impl Source {
    fn control(&self) -> Option<StreamControl> {
        self.stream.as_ref().map(StreamRequest::control)
    }

    /// Whether a worker that got no further may be waiting for a host.
    fn may_wait(&self) -> bool {
        self.control()
            .is_some_and(|control| control.loaded().is_none_or(|l| l.waiting))
    }

    fn same_stream(&self, other: &AudioInput) -> bool {
        matches!((&self.input, other),
            (AudioInput::Stream { request: a, .. }, AudioInput::Stream { request: b, .. })
                if a.same_audio(b))
    }
}

struct PendingSeek {
    target: f64,
    /// Where to continue if there is no such position.
    before: Option<f64>,
    asked: Instant,
    /// The worker is on it. Until then it is still on something older.
    sent: bool,
    /// The listener saw where this goes.
    shown: bool,
    trace: Option<seek_trace::Seek>,
    /// It goes back from another seek, which failed with this.
    failure: Option<String>,
}

/// Takes commands and feeds the output. It never waits for a host or a decoder.
struct Player {
    inbox: Receiver<Message>,
    /// Commands that came while a local load or seek was still under way.
    held: VecDeque<(u64, PlaybackCommand, Instant)>,
    trace_seeks: bool,
    /// For the workers.
    sender: Sender<Message>,
    events: async_channel::Sender<PlaybackEvent>,
    media_controls: Arc<dyn MediaControls>,
    output: OutputHandle,
    source: Option<Source>,
    worker: Option<Worker>,
    last_worker: u64,
    /// Workers in a row that a seek gave up on.
    given_up: u32,
    /// Held by every worker's threads that still run.
    alive: Arc<()>,
    lead: Lead,
    snapshot: PlaybackSnapshot,
    sleep: SleepTimer,
    skip_outro: f64,
    /// What the listener wants. The snapshot says it once the audio is open.
    playing: bool,
    /// The load has not opened yet.
    loading: bool,
    seek: Option<PendingSeek>,
    /// The duration of audio that opened but did not get to its position yet.
    opened: Option<f64>,
    /// What the worker last said about its times.
    clock: Clock,
    /// Everything is decoded.
    ended: bool,
    /// The output ran dry before the end, and when.
    dry: Option<Instant>,
    /// It was dry for long enough to say so.
    stalled: bool,
    /// Opened again where playback was, and nothing was decoded since. An end now
    /// means that the audio got shorter, not that it was heard.
    resumed: bool,
    /// Another copy of the audio is opening to follow what is queued.
    joining: bool,
    /// A changed file was opened again since the listener last asked for it.
    recovered: bool,
    /// So was one that kept changing, as one response.
    fell_back: bool,
    /// The engine's handles are gone.
    closed: bool,
    last_emit: Instant,
    last_virtual_tick: Instant,
}

impl Player {
    fn new(
        inbox: Receiver<Message>,
        sender: Sender<Message>,
        events: async_channel::Sender<PlaybackEvent>,
        muted: bool,
        media_controls: Arc<dyn MediaControls>,
    ) -> Self {
        let now = Instant::now();
        Self {
            inbox,
            trace_seeks: std::env::var_os("PODLIST_SEEK_TRACE").is_some_and(|s| s == "1"),
            held: VecDeque::new(),
            sender,
            events,
            media_controls,
            output: OutputHandle::new(muted),
            source: None,
            worker: None,
            last_worker: 0,
            given_up: 0,
            alive: Arc::new(()),
            lead: Lead::new(Supply::Local),
            snapshot: PlaybackSnapshot::default(),
            sleep: SleepTimer::default(),
            skip_outro: 0.0,
            playing: false,
            loading: false,
            seek: None,
            opened: None,
            clock: Clock::default(),
            ended: false,
            dry: None,
            stalled: false,
            resumed: false,
            joining: false,
            recovered: false,
            fell_back: false,
            closed: false,
            last_emit: now,
            last_virtual_tick: now,
        }
    }

    fn run(mut self) {
        loop {
            if !self.playing {
                if self.closed {
                    break;
                }
                self.lead.interrupt();
            }
            let message = self.next_message();
            if self.source.is_some() {
                let position = self.output().timeline.position();
                self.snapshot.position = position;
            }
            match message {
                Some(Message::Command(number, command, sent)) => {
                    if !self.accept(number, command, sent) {
                        self.media_controls.clear();
                        break;
                    }
                }
                Some(Message::Worker(id, outcome)) => {
                    if self.worker.as_ref().is_some_and(|w| w.id == id) {
                        self.hear(outcome);
                    }
                }
                Some(Message::Closed) => self.closed = true,
                None => {}
            }
            self.pass();
        }
        self.flush_seek_trace();
        self.leave_worker(true);
    }

    fn accept(&mut self, number: u64, command: PlaybackCommand, sent: Instant) -> bool {
        let trace = self.trace_seeks
            && self.playing
            && matches!(
                command,
                PlaybackCommand::Seek(_)
                    | PlaybackCommand::Skip(_)
                    | PlaybackCommand::JumpChapter(_)
            );
        let received = Instant::now();
        self.snapshot.command = number;
        let keep_running = self.obey(command);
        if trace
            && let Some(seek) = &mut self.seek
            && seek.asked >= received
        {
            seek.trace = Some(seek_trace::Seek {
                command: number,
                target: seek.target,
                sent,
                received,
            });
        }
        keep_running
    }

    fn next_message(&mut self) -> Option<Message> {
        let settling = self.is_settling();
        if !settling && let Some((number, command, sent)) = self.held.pop_front() {
            return Some(Message::Command(number, command, sent));
        }
        let message = match self.patience() {
            Some(limit) => self.inbox.recv_timeout(limit).ok(),
            None => self.inbox.recv().ok(),
        };
        match message {
            Some(Message::Command(number, command, sent)) if settling => {
                self.held.push_back((number, command, sent));
                None
            }
            message => message,
        }
    }

    /// Whether a load or seek is about to be done, so the next command can wait for it.
    fn is_settling(&self) -> bool {
        (self.loading || self.seek.is_some())
            && self.source.as_ref().is_some_and(|s| s.input.is_local())
            && self
                .worker
                .as_ref()
                .is_some_and(|w| !w.stuck_for(LOCAL_PATIENCE))
    }

    /// How long nothing needs attention unless a message comes.
    fn patience(&self) -> Option<Duration> {
        if self.is_settling() || (self.playing && !self.loading) {
            Some(Duration::from_millis(if self.ended { 5 } else { 15 }))
        } else {
            self.seek
                .as_ref()
                .is_some_and(|seek| !seek.sent || !seek.shown)
                .then_some(Duration::from_millis(15))
        }
    }

    fn output(&self) -> MutexGuard<'_, SharedAudioBuffer> {
        self.output
            .shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Drop queued audio and be at `position`.
    fn restart(&mut self, position: f64) {
        self.output().restart(position);
        self.snapshot.position = position;
        self.ended = false;
        self.resumed = false;
        self.joining = false;
    }

    /// [`Self::restart`] somewhere else, perhaps in another Chapter.
    fn move_to(&mut self, position: f64) {
        self.restart(position);
        self.sleep
            .retarget(&self.snapshot.chapters, position, false);
        self.sleep.show(&mut self.snapshot);
    }

    fn emit(&mut self) {
        self.snapshot.playing = self.playing && !self.loading;
        self.snapshot.buffering = self.loading || (self.playing && self.stalled);
        let snap = &self.snapshot;
        let _ = self.events.try_send(PlaybackEvent::Snapshot(snap.clone()));
        if snap.episode_id.is_empty() {
            self.media_controls.clear();
        } else {
            self.media_controls.update(&NowPlayingMetadata {
                title: snap.title.clone(),
                podcast: snap.podcast.clone(),
                artwork_url: (!snap.artwork_url.is_empty()).then(|| snap.artwork_url.clone()),
                duration_seconds: (snap.duration > 0.0).then_some(snap.duration),
                position_seconds: snap.position,
                playing: snap.playing,
                rate: snap.speed,
            });
        }
    }

    /// Start or stop the output, as the listener or the end of something wants.
    fn set_playing(&mut self, playing: bool) {
        if !playing {
            // A paused interval invalidates the latency even if playback
            // resumes before the worker reports its landing.
            if let Some(seek) = &mut self.seek {
                seek.trace = None;
            }
            self.output().trace.cancel();
        }
        self.playing = playing;
        self.enable_output();
        (self.dry, self.stalled) = (None, false);
        self.last_virtual_tick = Instant::now();
    }

    fn enable_output(&self) {
        let mut output = self.output();
        output.playing = self.playing && !self.loading;
        output.last_render = Instant::now();
    }

    /// Carry out a command. False for the last one.
    fn obey(&mut self, command: PlaybackCommand) -> bool {
        match command {
            PlaybackCommand::Shutdown => {
                self.set_playing(false);
                self.output().samples.clear();
                return false;
            }
            PlaybackCommand::Stop => {
                self.leave_worker(true);
                self.source = None;
                self.seek = None;
                self.loading = false;
                self.sleep = SleepTimer::default();
                self.set_playing(false);
                self.restart(0.0);
                self.snapshot = PlaybackSnapshot {
                    speed: self.snapshot.speed,
                    command: self.snapshot.command,
                    ..Default::default()
                };
                self.emit();
            }
            PlaybackCommand::Load(track) => self.load(*track),
            PlaybackCommand::SwitchInput(input) => self.switch(input),
            PlaybackCommand::Play => self.play(),
            PlaybackCommand::Pause => {
                self.set_playing(false);
                self.emit();
            }
            PlaybackCommand::Toggle if self.playing => {
                self.set_playing(false);
                self.emit();
            }
            PlaybackCommand::Toggle => self.play(),
            PlaybackCommand::Seek(target) => self.seek(target),
            PlaybackCommand::Skip(delta) => self.seek(self.snapshot.position + delta),
            PlaybackCommand::JumpChapter(index) => {
                if let Some(chapter) = self.snapshot.chapters.get(index) {
                    self.seek(chapter.start);
                }
            }
            PlaybackCommand::SetSkipOutro(seconds) => self.skip_outro = seconds.max(0.),
            PlaybackCommand::SetChapters(chapters) => self.snapshot.chapters = chapters,
            PlaybackCommand::SetSpeed(rate) => {
                let clamped = rate.clamp(0.5, 3.0);
                self.snapshot.speed = clamped;
                if let Some(worker) = &self.worker {
                    worker.set_speed(clamped);
                }
                self.emit();
            }
            PlaybackCommand::SetAudioSettings(settings) => {
                if let Some(worker) = &self.worker {
                    worker.set_audio_settings(settings.clone());
                }
                if let Some(source) = self.source.as_mut() {
                    source.settings = settings;
                }
            }
            PlaybackCommand::SetSleep(mode) => {
                let position = self.snapshot.position;
                self.sleep.set(mode, &self.snapshot.chapters, position);
                self.sleep.show(&mut self.snapshot);
                self.emit();
            }
        }
        true
    }

    fn load(&mut self, track: AudioTrack) {
        // The old stream ends now, not when its host answers. One request can be
        // loaded twice, and cancelling would end it for good.
        let again = self
            .source
            .as_ref()
            .is_some_and(|source| source.same_stream(&track.input));
        self.leave_worker(!again);
        self.given_up = 0;
        self.seek = None;
        (self.recovered, self.fell_back) = (false, false);
        self.skip_outro = track.skip_outro.max(0.);
        self.loading = true;
        self.set_playing(track.autoplay);
        self.snapshot = PlaybackSnapshot {
            episode_id: track.episode_id,
            playlist_id: track.playlist_id,
            title: track.title,
            podcast: track.podcast,
            artwork_url: track.artwork_url,
            duration: track.duration_hint.unwrap_or(0.0),
            speed: track.speed.clamp(0.5, 3.0),
            chapters: track.chapters,
            command: self.snapshot.command,
            ..Default::default()
        };
        let start = track.start_position.max(0.0);
        self.move_to(start);
        self.emit();

        self.lead = Lead::new(Supply::of(&track.input));
        self.source = Some(Source {
            stream: track.input.stream(),
            input: track.input,
            settings: track.audio_settings,
        });
        self.open(if start > 0.5 { start } else { 0.0 });
    }

    fn switch(&mut self, input: AudioInput) {
        if self.source.is_none() {
            return;
        }
        // Without one, playing or seeking opens the new input anyway.
        let working = self.worker.is_some();
        self.leave_worker(true);
        self.given_up = 0;
        (self.recovered, self.fell_back) = (false, false);
        self.lead = Lead::new(Supply::of(&input));
        if let Some(source) = self.source.as_mut() {
            source.stream = input.stream();
            source.input = input;
        }
        if let Some(seek) = self.seek.as_mut() {
            seek.sent = false;
        } else if self.loading {
            self.open(self.snapshot.position);
        } else if working && !self.ended {
            let end = self.output().timeline.end();
            // As in `resume`: an end before anything is decoded means that this copy is shorter.
            (self.joining, self.resumed) = (true, true);
            self.open(end);
        }
    }

    fn play(&mut self) {
        if self.source.is_none() {
            return;
        }
        self.snapshot.error.clear();
        self.set_playing(true);
        if self.worker.is_none() && self.seek.is_none() {
            // It failed, or its host did while playback was paused.
            (self.recovered, self.fell_back) = (false, false);
            self.resume(self.snapshot.position);
        }
        self.emit();
    }

    fn seek(&mut self, target: f64) {
        if self.source.is_none() {
            return;
        }
        let target = if self.snapshot.duration > 0.0 {
            target.clamp(0.0, self.snapshot.duration)
        } else {
            target.max(0.0)
        };
        let before = match &self.seek {
            Some(seek) => seek.before,
            None => Some(self.snapshot.position),
        };
        if self.worker.is_none() {
            (self.recovered, self.fell_back) = (false, false);
        }
        self.lead.interrupt();
        self.snapshot.error.clear();
        // Until it lands, and says what it is. No seek in such a file is sure to be exact.
        self.snapshot.position_approximate |= self.snapshot.duration_approximate;
        self.move_to(target);
        self.want(target, before);
        if self.stalled || self.loading {
            self.show_seek();
        }
    }

    fn want(&mut self, target: f64, before: Option<f64>) {
        let now = Instant::now();
        if self.playing {
            // It is quiet from now on, if it wasn't already.
            self.dry.get_or_insert(now);
        }
        self.seek = Some(PendingSeek {
            target,
            before,
            trace: None,
            asked: now,
            sent: false,
            shown: false,
            failure: None,
        });
    }

    fn show_seek(&mut self) {
        if let Some(seek) = self.seek.as_mut() {
            seek.shown = true;
        }
        self.emit();
    }

    /// Give the pending seek to the worker, or to a new one if this one is stuck.
    fn pursue_seek(&mut self) {
        let Some(seek) = self.seek.as_ref() else {
            return;
        };
        if !seek.shown && seek.asked.elapsed() >= BUFFERING_AFTER {
            self.stalled |= self.playing;
            self.show_seek();
        }
        let Some(seek) = self.seek.as_mut().filter(|seek| !seek.sent) else {
            return;
        };
        let target = seek.target;
        match self.worker.as_mut() {
            Some(worker) if worker.is_idle() => {
                seek.sent = true;
                worker.seek(target);
            }
            Some(worker) => {
                worker.interrupt();
                // Without the player, and this worker with its request.
                let left_behind = Arc::strong_count(&self.alive).saturating_sub(3);
                let patience = STUCK_AFTER * (1 << self.given_up.min(MOST_DOUBLINGS));
                if worker.stuck_for(patience)
                    && left_behind < MOST_LEFT_BEHIND
                    && self.source.as_ref().is_some_and(Source::may_wait)
                {
                    seek.sent = true;
                    self.given_up += 1;
                    self.open(target);
                }
            }
            None => {
                seek.sent = true;
                self.open(target);
            }
        }
    }

    /// Open the source with a new worker, which leaves the old one behind.
    fn open(&mut self, position: f64) {
        let arriving = self.worker.as_ref().and_then(Worker::hand_over);
        // They share a control, and cancelling would end the new one too.
        self.leave_worker(false);
        // The new one may read another version, with other times.
        self.snapshot.speech.clear();
        let Some(source) = &self.source else {
            return;
        };
        if let Err(error) = self.output.start() {
            return self.fail(format!("Could not start audio output: {error}"));
        }
        self.last_worker += 1;
        let reader = source
            .stream
            .as_ref()
            .map(|_| StreamReader::new(&self.alive, arriving));
        let input = match source.stream.as_ref().zip(reader.as_ref()) {
            Some((stream, reader)) => AudioInput::Stream {
                request: stream.read_by(reader),
                hint: source.input.hint().map(str::to_owned),
            },
            None => source.input.clone(),
        };
        let opening = Opening {
            input,
            output_rate: self.output.sample_rate,
            speed: self.snapshot.speed,
            settings: source.settings.clone(),
            at: (position > 0.0).then_some(position),
        };
        let sender = self.sender.clone();
        let alive = self.alive.clone();
        match Worker::open(self.last_worker, opening, reader, sender, alive) {
            Ok(worker) => self.worker = Some(worker),
            Err(error) => self.failed(DecoderError::Io(error)),
        }
    }

    /// Open the source again where playback was, and drop what came from before.
    fn resume(&mut self, position: f64) {
        self.seek = None;
        self.restart(position);
        self.resumed = true;
        self.open(position);
    }

    /// `cancel` also ends the stream for good, for everyone who watches it.
    fn leave_worker(&mut self, cancel: bool) {
        self.opened = None;
        if let Some(worker) = self.worker.take()
            && cancel
            && !worker.is_idle()
            && let Some(control) = self.source.as_ref().and_then(Source::control)
        {
            control.cancel();
        }
    }

    /// Something the current worker did.
    fn hear(&mut self, outcome: Outcome) {
        let Some(worker) = self.worker.as_mut() else {
            return;
        };
        match outcome {
            Outcome::Opened(clock) => {
                worker.progressed();
                self.clock = clock;
                self.opened = clock.duration.filter(|&d| d > 0.0);
                // A guess can be too short. The decoder knows what to do then.
                let Some(duration) = self.opened.filter(|_| !clock.approximate.duration) else {
                    return;
                };
                if let Some(target) = self.seek.as_ref().map(|s| s.target)
                    && target > duration
                {
                    // Another version than the one the listener seeked in.
                    let before = self.seek.as_ref().and_then(|s| s.before);
                    self.move_to(duration);
                    self.want(duration, before.map(|b| b.min(duration)));
                } else if self.resumed && self.snapshot.position > duration + END_SLACK {
                    self.fail(GONE.into());
                }
            }
            Outcome::Landed(result, clock) => {
                worker.finished();
                self.clock = clock;
                match (&self.seek, result) {
                    // The listener has moved on already.
                    (Some(seek), _) if !seek.sent => {}
                    (_, Ok(position)) => self.landed(position),
                    (_, Err(error)) => self.refused(error),
                }
            }
            Outcome::Audio {
                samples,
                spans,
                onsets,
            } => {
                worker.progressed();
                self.given_up = 0;
                // What was asked for before a seek is of no use.
                if self.seek.is_none() {
                    self.lead.refilled(Instant::now());
                    self.resumed &= samples.is_empty();
                    self.output().append(&samples, &spans);
                    speech::remember(&mut self.snapshot.speech, onsets);
                }
            }
            Outcome::Learned(clock) => {
                self.clock = clock;
                if self.seek.is_none() {
                    self.show_clock();
                }
            }
            Outcome::Decoded { ended } => {
                worker.finished();
                if self.seek.is_none() {
                    self.ended = ended;
                }
            }
            Outcome::Failed(error) => {
                self.worker = None;
                self.failed(error);
            }
        }
    }

    /// What the worker knows about its times.
    fn show_clock(&mut self) {
        let Clock {
            duration,
            approximate,
        } = self.clock;
        if let Some(duration) = duration.filter(|&d| d > 0.0) {
            self.snapshot.duration = duration;
        }
        self.snapshot.position_approximate = approximate.position;
        self.snapshot.duration_approximate = approximate.duration;
        self.snapshot.remaining_approximate = approximate.remaining;
    }

    /// The worker is at `position` and decodes from there.
    fn landed(&mut self, position: f64) {
        let trace = self.seek.as_ref().and_then(|s| s.trace);
        let failure = self.seek.take().and_then(|seek| seek.failure);
        if std::mem::take(&mut self.loading) {
            (self.dry, self.stalled) = (None, false);
        }
        self.opened = None;
        self.show_clock();
        if std::mem::take(&mut self.joining) {
            // Its audio goes behind what is queued.
        } else if self.resumed {
            // The listener didn't go anywhere, so the Chapter to sleep at stays.
            self.restart(position);
            self.resumed = true;
        } else {
            self.move_to(position);
        }
        self.lead.interrupt();
        if let Some(request) = trace.filter(|_| failure.is_none() && self.playing) {
            self.output().trace.pending = Some(seek_trace::PendingOutput {
                request,
                landed: Instant::now(),
                approximate: self.snapshot.position_approximate,
                first_pcm: None,
            });
        }
        self.enable_output();
        self.last_virtual_tick = Instant::now();
        match failure {
            Some(error) => self.complain(error),
            None => self.emit(),
        }
    }

    /// Say `error` about audio that is open. A session takes buffering for an opening,
    /// so right after that an error would mean that the load failed.
    fn complain(&mut self, error: String) {
        (self.dry, self.stalled) = (None, false);
        self.emit();
        self.snapshot.error = error;
        self.emit();
    }

    /// The source is open but could not get to the position asked for.
    fn refused(&mut self, error: DecoderError) {
        let position = self.snapshot.position;
        let duration = self.opened.unwrap_or(self.snapshot.duration);
        let at_end = duration > 0.0 && (position - duration).abs() <= END_SLACK;
        if error.audio_changed() {
            self.failed(error);
        } else if at_end && error.seek_refused() && !self.loading {
            self.landed(position);
            self.ended = true;
            self.resumed = false;
        } else if let Some(seek) = &self.seek {
            let Some(before) = seek.before else {
                return self.fail(error.to_string());
            };
            self.move_to(before);
            self.want(before, None);
            if let Some(seek) = self.seek.as_mut() {
                seek.failure = Some(error.to_string());
            }
        } else if self.resumed && error.seek_refused() {
            self.fail(GONE.into());
        } else if self.loading && error.seek_refused() {
            // A Position from when the audio was longer. Start it over.
            self.move_to(0.0);
            self.want(0.0, None);
        } else {
            self.fail(error.to_string());
        }
    }

    /// Whether to open changed audio again without being asked: once, and once more when
    /// that takes one response for all of it, which nothing can change halfway.
    fn may_reopen(&mut self) -> bool {
        let source = self.source.as_ref().and_then(|s| s.stream.as_ref());
        let first = !std::mem::replace(&mut self.recovered, true);
        let whole = source.is_some_and(StreamRequest::needs_whole)
            && !std::mem::replace(&mut self.fell_back, true);
        first || whole
    }

    /// The source can't be used any further.
    fn failed(&mut self, error: DecoderError) {
        if error.audio_changed() && self.seek.as_ref().is_none_or(|seek| seek.sent) {
            let wanted = self.playing || self.loading || self.seek.is_some();
            if wanted && self.may_reopen() {
                // Nothing of the old version may be joined to the new one.
                return self.resume(self.snapshot.position);
            }
        }
        match self.seek.take() {
            // It was still on something older. The seek opens it again.
            Some(seek) if !seek.sent => self.seek = Some(seek),
            Some(seek) => {
                if let Some(before) = seek.before {
                    self.move_to(before);
                }
                self.fail(error.to_string());
            }
            // Playing again opens it again, so there is nothing to say yet.
            None if !self.playing && !self.loading => self.leave_worker(false),
            None => self.fail(error.to_string()),
        }
    }

    /// Stop where playback is and say why.
    fn fail(&mut self, error: String) {
        self.leave_worker(false);
        self.seek = None;
        if std::mem::take(&mut self.loading) {
            self.source = None;
            self.set_playing(false);
            self.snapshot.error = error;
            self.emit();
        } else {
            self.set_playing(false);
            self.complain(error);
        }
    }

    /// The audio was heard to its end, or to where its outro starts.
    fn finish(&mut self) {
        self.set_playing(false);
        // Ending inside the Chapter that was to end counts too.
        let sleep_at_end = self.sleep.episode_end || self.sleep.chapter_end.is_some();
        if sleep_at_end {
            self.sleep = SleepTimer::default();
            self.sleep.show(&mut self.snapshot);
        }
        self.emit();
        let _ = self.events.try_send(PlaybackEvent::TrackEnded {
            episode_id: self.snapshot.episode_id.clone(),
            playlist_id: self.snapshot.playlist_id.clone(),
            sleep_at_end,
            command: self.snapshot.command,
        });
    }

    /// The sleep timer ran out.
    fn fall_asleep(&mut self) {
        self.sleep = SleepTimer::default();
        self.sleep.show(&mut self.snapshot);
        self.set_playing(false);
        self.emit();
    }

    /// Where to stop for the outro, once it's known where the audio ends.
    fn outro(&self) -> Option<f64> {
        let duration = self.snapshot.duration;
        let known = duration > 0. && !self.snapshot.remaining_approximate && self.seek.is_none();
        (self.skip_outro > 0. && known).then_some(duration - self.skip_outro)
    }

    fn flush_seek_trace(&self) {
        if !self.trace_seeks {
            return;
        }
        let (completed, signal) = {
            let mut output = self.output();
            (output.trace.completed.take(), output.trace.signal.take())
        };
        if let Some(measurement) = completed {
            measurement.log();
        }
        if let Some(signal) = signal {
            signal.log();
        }
    }

    /// Everything that time brings: the clock, sleep, the end and the next audio.
    fn pass(&mut self) {
        self.flush_seek_trace();
        self.pursue_seek();
        let outro = self.outro();
        // Whichever comes first.
        self.output().stop_at = [self.sleep.chapter_end, outro]
            .into_iter()
            .flatten()
            .reduce(f64::min);
        if !self.playing || self.loading {
            return;
        }
        if self.sleep.deadline.is_some_and(|at| Instant::now() >= at) {
            return self.fall_asleep();
        }

        if self.output.device.is_none() {
            // Headless / muted virtual clock: drain decoded frames at real-time pace.
            let elapsed = self.last_virtual_tick.elapsed();
            if elapsed >= Duration::from_millis(20) {
                self.last_virtual_tick = Instant::now();
                let consume = (elapsed.as_secs_f64() * self.output.sample_rate as f64) as usize;
                let mut b = self.output();
                let start = b.timeline.position();
                let frames = b.advance(consume);
                if frames > 0 {
                    b.trace.supplied(start, Instant::now(), "virtual", None);
                }
                b.samples.drain(..frames * 2);
            }
        } else {
            let failure = {
                let mut output = self.output();
                match output.error.take() {
                    Some(error) => Some(format!("Audio output failed: {error}")),
                    None if output.last_render.elapsed() >= OUTPUT_TIMEOUT => {
                        Some("Audio output stopped responding".into())
                    }
                    None => None,
                }
            };
            if let Some(error) = failure {
                self.output.stream = None;
                return self.fail(error);
            }
        }

        // What is heard, and how far the audio queued behind it reaches.
        let (position, decoded_to, queued, request) = {
            let b = self.output();
            let (position, end) = (b.timeline.position(), b.timeline.end());
            (position, end, b.samples.len() / 2, b.request)
        };
        self.snapshot.position = position;

        // End of Chapter: the output stops at the boundary. What is queued
        // past it stays there for when playback continues.
        if let Some(at) = self.sleep.chapter_end
            && position >= at - 0.001
        {
            self.snapshot.position = position.max(at);
            return self.fall_asleep();
        }

        // The output stops here too, however much is queued past it.
        if let Some(at) = outro
            && position >= at - 0.001
        {
            self.snapshot.position = position.max(at);
            return self.finish();
        }

        // Wait until buffered audio drains before signaling end-of-track.
        if self.ended && queued == 0 {
            let duration = self.snapshot.duration;
            let heard = duration > 0.0 && (position - duration).abs() <= END_SLACK;
            if self.resumed && !heard {
                return self.fail(GONE.into());
            }
            return self.finish();
        }
        let ended = self.ended || outro.is_some_and(|at| decoded_to >= at);

        let now = Instant::now();
        self.dry = (queued == 0).then(|| self.dry.unwrap_or(now));
        let stalled = self
            .dry
            .is_some_and(|since| now.duration_since(since) >= BUFFERING_AFTER);
        if stalled != self.stalled {
            if stalled {
                // Buffering says nothing about the Position, so say that first. An
                // error that playback went on after is old by now.
                self.emit();
                self.snapshot.error.clear();
            }
            self.stalled = stalled;
            self.emit();
            self.last_emit = now;
        }

        if !ended
            && self.seek.is_none()
            && let Some(worker) = self.worker.as_mut().filter(|w| w.is_idle())
        {
            let wanted = self.lead.frames(now, self.output.sample_rate, request);
            if queued < wanted {
                worker.decode(wanted - queued);
            }
        }

        if self.last_emit.elapsed() >= Duration::from_millis(200) {
            self.last_emit = Instant::now();
            self.sleep.show(&mut self.snapshot);
            self.emit();
        }
    }
}

#[cfg(test)]
#[allow(clippy::panic)]
mod tests {
    use super::*;
    use crate::playback::AudioDecoder;

    fn chapters(starts: &[f64]) -> Vec<Chapter> {
        starts
            .iter()
            .map(|&start| Chapter {
                start,
                title: String::new(),
                artwork: None,
                url: None,
            })
            .collect()
    }

    #[test]
    fn chapter_end_is_the_next_start_with_the_chapter_lines_lead() {
        let list = chapters(&[0.0, 60.0, 120.0]);
        assert_eq!(chapter_end(&list, 0.0), Some(60.0));
        assert_eq!(chapter_end(&list, 59.0), Some(60.0));
        // Within half a second of 60 the line already shows the second Chapter.
        assert_eq!(chapter_end(&list, 59.6), Some(120.0));
        assert_eq!(chapter_end(&list, 130.0), None);
        assert_eq!(chapter_end(&chapters(&[30.0]), 5.0), Some(30.0));
        assert_eq!(chapter_end(&[], 5.0), None);
        assert_eq!(
            chapter_end(&chapters(&[120.0, 0.0, 60.0]), 10.0),
            Some(60.0)
        );
    }

    #[test]
    fn sleep_at_chapter_end_follows_seeks_and_falls_back_to_episode_end() {
        let list = chapters(&[0.0, 60.0, 120.0]);
        let mut sleep = SleepTimer::default();
        sleep.set(Some(SleepMode::ChapterEnd), &list, 10.0);
        assert_eq!(sleep.chapter_end, Some(60.0));
        assert_eq!(sleep.mode(Instant::now()), Some(SleepMode::ChapterEnd));

        sleep.retarget(&list, 70.0, false);
        assert_eq!(sleep.chapter_end, Some(120.0));

        sleep.retarget(&list, 130.0, false);
        assert_eq!(sleep.chapter_end, None);
        assert!(sleep.episode_end);
        assert_eq!(sleep.mode(Instant::now()), Some(SleepMode::EpisodeEnd));

        // A seek leaves other modes alone.
        sleep.set(Some(SleepMode::EpisodeEnd), &list, 10.0);
        sleep.retarget(&list, 10.0, false);
        assert_eq!(sleep.chapter_end, None);
        assert!(sleep.episode_end);

        sleep.set(Some(SleepMode::ChapterEnd), &[], 10.0);
        assert_eq!(sleep.mode(Instant::now()), Some(SleepMode::EpisodeEnd));

        sleep.set(None, &list, 10.0);
        assert!(!sleep.active());
        assert_eq!(sleep.mode(Instant::now()), None);
    }

    /// Seconds between two passes of the worker when it only sleeps, at worst.
    const WAKE: f64 = 0.034;

    /// Noise with a tone, which never repeats, at `rate` in 16-bit stereo.
    fn speech(rate: u32, seconds: f64) -> AudioInput {
        let frames = (rate as f64 * seconds) as u32;
        let mut out = b"RIFF".to_vec();
        out.extend((36 + frames * 4).to_le_bytes());
        out.extend(b"WAVEfmt ");
        out.extend(16u32.to_le_bytes());
        out.extend([1u16, 2].map(u16::to_le_bytes).concat());
        out.extend([rate, rate * 4].map(u32::to_le_bytes).concat());
        out.extend([4u16, 16].map(u16::to_le_bytes).concat());
        out.extend(b"data");
        out.extend((frames * 4).to_le_bytes());
        let mut seed = 1u32;
        for i in 0..frames {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let tone = (std::f64::consts::TAU * 220.0 * i as f64 / rate as f64).sin();
            let s = (tone * 8_000.0) as i16 + (seed >> 21) as i16;
            out.extend([s, -s].map(i16::to_le_bytes).concat());
        }
        AudioInput::Memory {
            bytes: out,
            hint: Some("wav".into()),
        }
    }

    #[test]
    fn trace_waits_for_new_audio_and_distinguishes_silence_from_signal() {
        let rig = Rig::new(Supply::Local, 48_000, 512, 1., 1.);
        let mut b = rig.shared();
        let sent = Instant::now();
        let request = seek_trace::Seek {
            sent,
            received: sent,
            target: 0.25,
            command: 7,
        };
        let arm = || seek_trace::PendingOutput {
            request,
            landed: sent,
            approximate: false,
            first_pcm: None,
        };
        b.trace.pending = Some(arm());
        b.restart(0.25);
        assert!(b.trace.pending.is_none());
        b.trace.pending = Some(arm());
        let predicted = sent + Duration::from_millis(50);
        let mut out = [1.; 96];
        b.render(&mut out, 2, 48000, Some(predicted));
        assert!(b.trace.completed.is_none() && out.iter().all(|s| *s == 0.));
        let mut pcm = [0.; 192];
        pcm[144] = 0.25;
        b.append(
            &pcm,
            &[SourceSpan {
                frames: 96.,
                start: 0.25,
                end: 0.252,
            }],
        );
        b.render(&mut out, 2, 48000, Some(predicted));
        assert!(b.trace.completed.take().is_some() && b.trace.signal.is_none());
        b.render(
            &mut out,
            2,
            48000,
            Some(predicted + Duration::from_millis(1)),
        );
        assert_eq!(out[48], 0.25);
        let Some(signal) = b.trace.signal.take() else {
            panic!("no signal")
        };
        assert_eq!(signal.command, 7);
        assert_eq!(
            signal.predicted,
            Some(predicted + Duration::from_micros(1500))
        );
    }

    /// The worker's refills against an output device, on a simulated clock.
    struct Rig {
        decoder: AudioDecoder,
        shared: Mutex<SharedAudioBuffer>,
        lead: Lead,
        rate: u32,
        request: usize,
        start: Instant,
        clock: f64,
        requests: usize,
        queued: Vec<f32>,
        heard: Vec<f32>,
        /// The queue was full once, so silence from now on is a dropout.
        filled: bool,
        /// All of the file is queued, so silence is the end.
        drained: bool,
        dropouts: usize,
    }

    impl Rig {
        fn new(supply: Supply, rate: u32, request: usize, speed: f64, seconds: f64) -> Self {
            let settings = ResolvedAudioSettings::default();
            Self {
                decoder: AudioDecoder::open(speech(44_100, seconds), rate, speed, &settings)
                    .unwrap_or_else(|e| panic!("{e}")),
                shared: Mutex::new(SharedAudioBuffer {
                    samples: VecDeque::new(),
                    timeline: Timeline::default(),
                    trace: Default::default(),
                    stop_at: None,
                    request: 0,
                    playing: true,
                    last_render: Instant::now(),
                    error: None,
                }),
                lead: Lead::new(supply),
                rate,
                request,
                start: Instant::now(),
                clock: 0.0,
                requests: 0,
                queued: Vec::new(),
                heard: Vec::new(),
                filled: false,
                drained: false,
                dropouts: 0,
            }
        }

        fn shared(&self) -> std::sync::MutexGuard<'_, SharedAudioBuffer> {
            self.shared.lock().unwrap_or_else(PoisonError::into_inner)
        }

        /// Let `seconds` pass, in which the device takes what it asks for.
        fn wait(&mut self, seconds: f64) {
            self.clock += seconds;
            let mut data = vec![0.0; self.request * 2];
            while (self.requests * self.request) as f64 <= self.clock * self.rate as f64 {
                self.requests += 1;
                let before = self.shared().samples.len();
                self.shared().render(&mut data, 2, self.rate, None);
                let played = before - self.shared().samples.len();
                assert!(data[played..].iter().all(|&s| s == 0.0));
                self.heard.extend(&data[..played]);
                if played < data.len() && self.filled && !self.drained {
                    self.dropouts += 1;
                }
            }
        }

        /// One pass of the worker, whose decoding takes `decoding` seconds.
        /// False once everything was heard.
        fn pass(&mut self, decoding: f64) -> bool {
            let (queued, request) = {
                let b = self.shared();
                (b.samples.len() / 2, b.request)
            };
            let now = self.start + Duration::from_secs_f64(self.clock);
            if queued >= self.lead.frames(now, self.rate, request) {
                self.filled = true;
                self.wait(WAKE);
                return true;
            }
            self.wait(decoding);
            let mut samples = Vec::new();
            match self.decoder.decode_next_into(&mut samples) {
                Ok(true) => {
                    self.shared().append(&samples, self.decoder.source_spans());
                    self.queued.extend(&samples);
                }
                Ok(false) if queued == 0 => return false,
                Ok(false) => {
                    self.drained = true;
                    self.wait(0.005);
                }
                Err(err) => panic!("{err}"),
            }
            true
        }

        fn play(&mut self, seconds: f64) {
            let until = self.clock + seconds;
            while self.clock < until {
                assert!(self.pass(0.002), "ended early");
            }
        }

        /// Seconds of audio that plays before anything decoded from now on.
        fn ahead(&self) -> f64 {
            (self.queued.len() - self.heard.len()) as f64 / 2.0 / self.rate as f64
        }

        /// Play to the end of the file. Everything queued was heard once, in
        /// order, and the Position reached the end.
        fn finish(mut self, seconds: f64, what: &str) {
            while self.pass(0.002) {}
            assert_eq!(self.dropouts, 0, "{what}");
            assert!(self.heard == self.queued, "{what}: skipped or repeated");
            let position = self.shared().timeline.position();
            assert!((position - seconds).abs() < 1e-3, "{what}: {position}");
        }
    }

    #[test]
    fn a_new_speed_is_heard_soon_without_a_dropout_or_lost_audio() {
        for (rate, request) in [
            (16_000, 512),
            (44_100, 128),
            (48_000, 512),
            (48_000, 4_096),
            (96_000, 1_024),
        ] {
            for speeds in [[1.0, 1.5], [2.0, 1.0], [2.5, 3.0], [0.5, 2.0]] {
                let what = format!("{rate} Hz by {request}, {speeds:?}");
                let mut rig = Rig::new(Supply::Local, rate, request, speeds[0], 1.8);
                // The longest a WAV packet plays, at the old speed.
                let packet = 1_152.0 / 44_100.0 / speeds[0] + 0.02;
                let most = 0.08 + request as f64 / rate as f64 + packet;
                for speed in [speeds[1], speeds[0], speeds[1]] {
                    rig.play(0.15);
                    let ahead = rig.ahead();
                    assert!(ahead < most, "{what}: {ahead}");
                    rig.decoder.set_speed(speed);
                }
                rig.finish(1.8, &what);
            }
        }
    }

    #[test]
    fn a_slow_worker_queues_more_until_it_is_quick_again() {
        let mut rig = Rig::new(Supply::Local, 48_000, 512, 1.0, 50.0);
        rig.play(1.0);
        rig.pass(0.07);
        assert_eq!(rig.dropouts, 0, "one short stall");
        // Too long for the short queue. It may happen once, not every time.
        while rig.dropouts == 0 {
            rig.pass(0.2);
        }
        rig.play(1.0);
        rig.dropouts = 0;
        for _ in 0..5 {
            rig.play(1.0);
            assert!(rig.ahead() > 0.3 && rig.ahead() < 0.55, "{}", rig.ahead());
            rig.pass(0.2);
        }
        assert_eq!(rig.dropouts, 0);
        rig.play(32.0);
        assert!(rig.ahead() < 0.12, "{}", rig.ahead());
        rig.finish(50.0, "after stalls");
    }

    #[test]
    fn input_that_can_block_keeps_the_long_queue_and_shortens_without_a_cut() {
        let mut rig = Rig::new(Supply::Unbuffered, 48_000, 512, 1.5, 12.0);
        rig.play(1.0);
        for _ in 0..4 {
            // A host that takes 440 ms to answer.
            rig.pass(0.44);
            rig.play(1.0);
        }
        assert_eq!(rig.dropouts, 0);
        assert!(rig.ahead() > 0.4, "{}", rig.ahead());
        rig.lead = Lead::new(Supply::Local);
        rig.play(1.0);
        assert!(rig.ahead() < 0.12, "{}", rig.ahead());
        rig.finish(12.0, "now loaded");
    }

    #[test]
    fn a_pause_or_seek_is_not_a_slow_worker() {
        let mut lead = Lead::new(Supply::Local);
        let start = Instant::now();
        let short = lead.frames(start, 48_000, 512);
        assert_eq!(short, 3_840 + 512);
        lead.interrupt();
        let later = start + Duration::from_secs(5);
        assert_eq!(lead.frames(later, 48_000, 512), short);
        let stalled = later + Duration::from_secs(5);
        assert_eq!(lead.frames(stalled, 48_000, 512), 24_000 + 512);
    }

    #[test]
    fn a_stream_is_trusted_only_with_enough_loaded() {
        let loaded = |ahead, waiting| {
            Some(Loaded {
                ahead,
                total: 50_000_000,
                waiting,
            })
        };
        assert!(can_run_dry(None));
        assert!(can_run_dry(loaded(STREAM_MARGIN - 1, false)));
        assert!(can_run_dry(loaded(2_000_000, true)));
        assert!(!can_run_dry(loaded(STREAM_MARGIN, false)));
    }

    /// Connecting can't be interrupted, so the threads that do must stay few.
    #[test]
    fn a_seek_opens_no_worker_while_too_many_threads_are_left() {
        // Accepts connections and never answers.
        let host = std::net::TcpListener::bind("127.0.0.1:0").unwrap_or_else(|e| panic!("{e}"));
        let address = host.local_addr().unwrap_or_else(|e| panic!("{e}"));
        let (sender, inbox) = channel();
        let (events, _heard) = async_channel::unbounded();
        let mut player = Player::new(inbox, sender, events, true, Arc::new(NoopMediaControls));
        player.load(AudioTrack {
            episode_id: "a".into(),
            playlist_id: String::new(),
            title: String::new(),
            podcast: String::new(),
            artwork_url: String::new(),
            input: AudioInput::RemoteUrl {
                url: format!("http://{address}/a.wav"),
                bearer: None,
                hint: None,
            },
            start_position: 0.0,
            duration_hint: None,
            speed: 1.0,
            skip_outro: 0.0,
            audio_settings: ResolvedAudioSettings::default(),
            chapters: Vec::new(),
            autoplay: true,
        });
        let threads = vec![player.alive.clone(); MOST_LEFT_BEHIND + 1];
        for target in [10.0, 20.0] {
            player.seek(target);
            thread::sleep(STUCK_AFTER * 2);
            player.pass();
            assert_eq!(player.last_worker, 1);
        }
        drop(threads);
        player.pass();
        assert_eq!(player.last_worker, 2);
        assert_eq!(player.snapshot.position, 20.0);
        // Once the second asks too, only the first can let go of a thread.
        let _asked = [(); 2].map(|()| host.accept().unwrap_or_else(|e| panic!("{e}")));
        // The first one is gone, though its host never said anything. Waiting for that
        // would take 30 seconds.
        let deadline = Instant::now() + Duration::from_secs(20);
        while Arc::strong_count(&player.alive) > 3 {
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(5));
        }
        player.leave_worker(true);
        while Arc::strong_count(&player.alive) > 1 {
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn speech_track() -> AudioTrack {
        AudioTrack {
            episode_id: "a".into(),
            playlist_id: String::new(),
            title: String::new(),
            podcast: String::new(),
            artwork_url: String::new(),
            input: speech(44_100, 3.0),
            start_position: 0.0,
            duration_hint: None,
            speed: 2.0,
            skip_outro: 1.5,
            audio_settings: ResolvedAudioSettings::default(),
            chapters: Vec::new(),
            autoplay: true,
        }
    }

    #[test]
    fn seek_trace_excludes_pauses_before_the_worker_lands() {
        for initially_playing in [true, false] {
            let (sender, inbox) = channel();
            let (events, _heard) = async_channel::unbounded();
            let mut player = Player::new(inbox, sender, events, true, Arc::new(NoopMediaControls));
            player.trace_seeks = true;
            player.source = Some(Source {
                input: speech(44100, 2.),
                stream: None,
                settings: ResolvedAudioSettings::default(),
            });
            player.set_playing(initially_playing);
            player.accept(1, PlaybackCommand::Seek(1.), Instant::now());
            assert_eq!(
                player.seek.as_ref().is_some_and(|s| s.trace.is_some()),
                initially_playing
            );
            if initially_playing {
                player.accept(2, PlaybackCommand::Pause, Instant::now());
            }
            player.accept(3, PlaybackCommand::Play, Instant::now());
            player.landed(1.);
            assert!(player.playing && player.output().trace.pending.is_none());
        }
    }

    /// Drive the real command queue, worker and mixer with a synthetic sink.
    /// Validate every sample of the first callback against uninterrupted audio.
    #[test]
    fn sent_seek_reaches_the_correct_output_samples() -> Result<(), Box<dyn std::error::Error>> {
        let (messages, inbox) = channel();
        let (events, _heard) = async_channel::unbounded();
        let engine = PlaybackEngine {
            line: Arc::new(Line {
                messages: messages.clone(),
                sent: Mutex::default(),
            }),
        };
        let (tx, rx) = channel();
        let mut track = speech_track();
        track.speed = 1.;
        track.skip_outro = 0.;
        let mut linear = AudioDecoder::open(track.input.clone(), 44100, 1., &track.audio_settings)?;
        let mut expected = vec![];
        let at = 44100 * 2;
        while expected.len() < at + 512 && linear.decode_next_into(&mut expected)? {}
        let thread = thread::spawn(move || {
            let mut player =
                Player::new(inbox, messages, events, true, Arc::new(NoopMediaControls));
            player.trace_seeks = true;
            player.output.sample_rate = 44100;
            player.load(track);
            // Use the device callback path without opening a physical stream.
            player.output.device = Some(|| None);
            let _ = tx.send(player.output.shared.clone());
            player.run();
        });
        let buffer = rx.recv_timeout(Duration::from_secs(5))?;
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut requested = None;
        let mut out = [0.; 512];
        let mut verified = false;
        while Instant::now() < deadline {
            thread::sleep(Duration::from_micros(5805));
            let mut b = buffer.lock().unwrap_or_else(PoisonError::into_inner);
            if requested.is_none() && b.samples.len() >= out.len() {
                requested = Some((Instant::now(), engine.send(PlaybackCommand::Seek(1.))));
                continue;
            }
            let pending = b.trace.pending.as_ref().map(|p| p.request.command);
            b.render(&mut out, 2, 44100, None);
            if let Some((start, id)) = requested
                && pending == Some(id)
                && b.trace.completed.is_some()
            {
                let elapsed = start.elapsed();
                assert_eq!(out[..], expected[at..at + out.len()]);
                assert!(out.iter().any(|s| s.abs() >= 0.001));
                println!(
                    "podlist-reference {}",
                    serde_json::json!({
                        "route":"simulated_callback", "verified_output_ms": elapsed.as_secs_f64()*1000., "target_s":1., "compared_frames":256
                    })
                );
                verified = true;
                break;
            }
        }
        engine.send(PlaybackCommand::Shutdown);
        assert!(thread.join().is_ok() && verified);
        Ok(())
    }

    #[test]
    fn a_missing_device_fails_the_load_without_starting_virtual_playback() {
        let (sender, inbox) = channel();
        let (events, heard) = async_channel::unbounded();
        let mut player = Player::new(inbox, sender, events, false, Arc::new(NoopMediaControls));
        player.output.device = Some(|| None);
        player.load(speech_track());
        player.pass();
        assert_eq!(player.last_worker, 0);
        assert!(matches!(heard.try_recv(), Ok(PlaybackEvent::Snapshot(s)) if s.buffering));
        assert!(matches!(heard.try_recv(), Ok(PlaybackEvent::Snapshot(s))
            if !s.playing && !s.buffering && s.error.contains("No audio output device")));
        assert!(heard.is_empty());
    }

    #[test]
    fn a_disconnected_device_stops_at_the_last_heard_position_even_with_audio_queued() {
        for reported in [true, false] {
            let (sender, inbox) = channel();
            let (events, heard) = async_channel::unbounded();
            let mut player = Player::new(inbox, sender, events, false, Arc::new(NoopMediaControls));
            player.output.device = Some(|| None);
            player.set_playing(true);
            player.restart(1.0);
            player.ended = true;
            {
                let mut output = player.output();
                output.append(
                    &[0.1; 96],
                    &[SourceSpan {
                        frames: 48.0,
                        start: 1.0,
                        end: 1.001,
                    }],
                );
                if reported {
                    output.error = Some(cpal::StreamError::DeviceNotAvailable);
                } else {
                    output.last_render -= OUTPUT_TIMEOUT;
                }
            }
            player.last_virtual_tick -= Duration::from_secs(1);
            player.pass();
            assert!(!player.playing);
            assert_eq!(player.output().samples.len(), 96);
            assert!(matches!(heard.try_recv(), Ok(PlaybackEvent::Snapshot(s))
                if !s.playing && s.position == 1.0));
            assert!(matches!(heard.try_recv(), Ok(PlaybackEvent::Snapshot(s))
                if !s.playing && !s.buffering && s.error.contains("Audio output")));
            assert!(heard.is_empty());
        }
    }

    /// After a slow moment more is queued, which may reach far into the outro.
    #[test]
    fn the_outro_is_not_heard_however_much_is_queued() {
        let (sender, inbox) = channel();
        let (events, heard) = async_channel::unbounded();
        let mut player = Player::new(inbox, sender, events, true, Arc::new(NoopMediaControls));
        player.load(speech_track());
        player.lead.slowest = MOST_AHEAD;
        player.lead.slowest_at = Some(Instant::now());
        player.closed = true;
        player.run();
        let mut last = 0.0;
        let mut ended = 0;
        while let Ok(event) = heard.try_recv() {
            match event {
                PlaybackEvent::Snapshot(s) => last = s.position,
                PlaybackEvent::TrackEnded { .. } => ended += 1,
            }
        }
        assert_eq!(ended, 1);
        assert!((1.5..1.501).contains(&last), "{last}");
    }

    #[test]
    fn a_timed_sleep_reports_the_seconds_left() {
        let mut sleep = SleepTimer::default();
        sleep.set(Some(SleepMode::AfterSeconds(600.0)), &[], 0.0);
        let Some(SleepMode::AfterSeconds(left)) = sleep.mode(Instant::now()) else {
            panic!("expected a timed sleep");
        };
        assert!(left > 595.0 && left <= 600.0, "{left}");
        let mut snapshot = PlaybackSnapshot::default();
        sleep.show(&mut snapshot);
        assert!(snapshot.sleep_active);
    }
}
