//! Portable audio playback engine: Symphonia + `podlist-audio` DSP + WSOLA + `cpal`
//! output + sleep timer + chapter tracking + OS media controls.

use super::decoder::AudioDecoder;
use super::stream::AudioInput;
use crate::domain::types::{Chapter, ResolvedAudioSettings};
use crate::platform::{MediaControls, NoopMediaControls, NowPlayingMetadata};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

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
    Play,
    Pause,
    Toggle,
    Seek(f64),
    Skip(f64),
    SetSpeed(f64),
    SetSkipOutro(f64),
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
    pub speed: f64,
    pub sleep_active: bool,
    /// The sleep timer's mode, with the seconds left for a timed sleep.
    pub sleep: Option<SleepMode>,
    pub chapters: Vec<Chapter>,
    pub error: String,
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
            speed: 1.0,
            sleep_active: false,
            sleep: None,
            chapters: Vec::new(),
            error: String::new(),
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
    },
}

struct SharedAudioBuffer {
    samples: VecDeque<f32>,
    playing: bool,
    muted: bool,
}

/// Handle to the dedicated playback worker thread.
#[derive(Clone)]
pub struct PlaybackEngine {
    commands: async_channel::Sender<PlaybackCommand>,
}

impl PlaybackEngine {
    pub fn spawn(
        muted: bool,
        media_controls: Arc<dyn MediaControls>,
    ) -> (Self, async_channel::Receiver<PlaybackEvent>) {
        let (cmd_tx, cmd_rx) = async_channel::unbounded();
        let (evt_tx, evt_rx) = async_channel::unbounded();

        let _ = thread::Builder::new()
            .name("podlist-playback".into())
            .spawn(move || {
                run_playback_worker(cmd_rx, evt_tx, muted, media_controls);
            });

        (Self { commands: cmd_tx }, evt_rx)
    }

    pub fn spawn_headless(muted: bool) -> (Self, async_channel::Receiver<PlaybackEvent>) {
        Self::spawn(muted, Arc::new(NoopMediaControls))
    }

    pub fn send(&self, cmd: PlaybackCommand) {
        let _ = self.commands.try_send(cmd);
    }
}

struct OutputHandle {
    _stream: Option<cpal::Stream>,
    sample_rate: u32,
    shared: Arc<Mutex<SharedAudioBuffer>>,
}

fn open_output(muted: bool) -> OutputHandle {
    let shared = Arc::new(Mutex::new(SharedAudioBuffer {
        samples: VecDeque::with_capacity(48_000 * 4),
        playing: false,
        muted,
    }));

    if muted {
        return OutputHandle {
            _stream: None,
            sample_rate: 48_000,
            shared,
        };
    }

    let host = cpal::default_host();
    let Some(device) = host.default_output_device() else {
        return OutputHandle {
            _stream: None,
            sample_rate: 48_000,
            shared,
        };
    };
    let Ok(default_cfg) = device.default_output_config() else {
        return OutputHandle {
            _stream: None,
            sample_rate: 48_000,
            shared,
        };
    };
    let sample_rate = default_cfg.sample_rate().0;
    let channels = default_cfg.channels().max(1) as usize;
    let config: cpal::StreamConfig = default_cfg.into();
    let buf_ref = shared.clone();

    let stream = device
        .build_output_stream(
            &config,
            move |data: &mut [f32], _| {
                let Ok(mut state) = buf_ref.lock() else {
                    data.fill(0.0);
                    return;
                };
                if !state.playing {
                    data.fill(0.0);
                    return;
                }
                for frame in data.chunks_mut(channels) {
                    let l = state.samples.pop_front().unwrap_or(0.0);
                    let r = state.samples.pop_front().unwrap_or(l);
                    let gain = if state.muted { 0.0 } else { 1.0 };
                    frame[0] = l * gain;
                    if channels > 1 {
                        frame[1] = r * gain;
                    }
                    for extra in frame.iter_mut().skip(2) {
                        *extra = 0.0;
                    }
                }
            },
            |_err| {},
            None,
        )
        .ok();

    if let Some(ref s) = stream {
        let _ = s.play();
    }

    OutputHandle {
        _stream: stream,
        sample_rate,
        shared,
    }
}

fn run_playback_worker(
    commands: async_channel::Receiver<PlaybackCommand>,
    events: async_channel::Sender<PlaybackEvent>,
    muted: bool,
    media_controls: Arc<dyn MediaControls>,
) {
    let output = open_output(muted);
    let mut decoder: Option<AudioDecoder> = None;
    let mut snapshot = PlaybackSnapshot::default();
    let mut sleep = SleepTimer::default();
    let mut skip_outro = 0.0;
    let mut last_emit = Instant::now();
    let mut last_virtual_tick = Instant::now();
    let mut decode_scratch: Vec<f32> = Vec::with_capacity(8192);

    let emit = |snap: &PlaybackSnapshot,
                events: &async_channel::Sender<PlaybackEvent>,
                controls: &Arc<dyn MediaControls>| {
        let _ = events.try_send(PlaybackEvent::Snapshot(snap.clone()));
        if snap.episode_id.is_empty() {
            controls.clear();
        } else {
            controls.update(&NowPlayingMetadata {
                title: snap.title.clone(),
                podcast: snap.podcast.clone(),
                artwork_url: (!snap.artwork_url.is_empty()).then(|| snap.artwork_url.clone()),
                duration_seconds: (snap.duration > 0.0).then_some(snap.duration),
                position_seconds: snap.position,
                playing: snap.playing,
                rate: snap.speed,
            });
        }
    };

    loop {
        let cmd = if snapshot.playing {
            commands.try_recv().ok()
        } else {
            match commands.recv_blocking() {
                Ok(c) => Some(c),
                Err(_) => break,
            }
        };

        if let Some(cmd) = cmd {
            match cmd {
                PlaybackCommand::Shutdown => {
                    if let Ok(mut b) = output.shared.lock() {
                        b.playing = false;
                        b.samples.clear();
                    }
                    media_controls.clear();
                    break;
                }
                PlaybackCommand::Stop => {
                    decoder = None;
                    sleep = SleepTimer::default();
                    if let Ok(mut b) = output.shared.lock() {
                        b.playing = false;
                        b.samples.clear();
                    }
                    snapshot = PlaybackSnapshot {
                        speed: snapshot.speed,
                        ..Default::default()
                    };
                    emit(&snapshot, &events, &media_controls);
                }
                PlaybackCommand::Load(track) => {
                    skip_outro = track.skip_outro.max(0.);
                    if let Ok(mut b) = output.shared.lock() {
                        b.playing = false;
                        b.samples.clear();
                    }
                    snapshot = PlaybackSnapshot {
                        episode_id: track.episode_id.clone(),
                        playlist_id: track.playlist_id.clone(),
                        title: track.title.clone(),
                        podcast: track.podcast.clone(),
                        artwork_url: track.artwork_url.clone(),
                        playing: false,
                        buffering: true,
                        position: track.start_position.max(0.0),
                        duration: track.duration_hint.unwrap_or(0.0),
                        speed: track.speed.clamp(0.5, 3.0),
                        sleep_active: false,
                        sleep: None,
                        chapters: track.chapters.clone(),
                        error: String::new(),
                    };
                    sleep.retarget(&snapshot.chapters, snapshot.position, false);
                    sleep.show(&mut snapshot);
                    emit(&snapshot, &events, &media_controls);

                    match AudioDecoder::open(
                        track.input,
                        output.sample_rate,
                        snapshot.speed,
                        &track.audio_settings,
                    ) {
                        Ok(mut dec) => {
                            if let Some(dur) = dec.duration_seconds()
                                && dur > 0.0
                            {
                                snapshot.duration = dur;
                            }
                            if track.start_position > 0.5 {
                                let _ = dec.seek(track.start_position);
                                snapshot.position = dec.position_seconds();
                                sleep.retarget(&snapshot.chapters, snapshot.position, false);
                                sleep.show(&mut snapshot);
                            }
                            snapshot.buffering = false;
                            snapshot.playing = track.autoplay;
                            decoder = Some(dec);
                            if let Ok(mut b) = output.shared.lock() {
                                b.playing = track.autoplay;
                            }
                            last_virtual_tick = Instant::now();
                            emit(&snapshot, &events, &media_controls);
                        }
                        Err(err) => {
                            decoder = None;
                            snapshot.buffering = false;
                            snapshot.playing = false;
                            snapshot.error = err.to_string();
                            emit(&snapshot, &events, &media_controls);
                        }
                    }
                }
                PlaybackCommand::Play => {
                    if decoder.is_some() {
                        snapshot.playing = true;
                        snapshot.error.clear();
                        if let Ok(mut b) = output.shared.lock() {
                            b.playing = true;
                        }
                        last_virtual_tick = Instant::now();
                        emit(&snapshot, &events, &media_controls);
                    }
                }
                PlaybackCommand::Pause => {
                    snapshot.playing = false;
                    if let Ok(mut b) = output.shared.lock() {
                        b.playing = false;
                    }
                    emit(&snapshot, &events, &media_controls);
                }
                PlaybackCommand::Toggle => {
                    if decoder.is_some() {
                        snapshot.playing = !snapshot.playing;
                        if let Ok(mut b) = output.shared.lock() {
                            b.playing = snapshot.playing;
                        }
                        last_virtual_tick = Instant::now();
                        emit(&snapshot, &events, &media_controls);
                    }
                }
                PlaybackCommand::Seek(target) => {
                    if let Some(dec) = decoder.as_mut() {
                        let clamped = if snapshot.duration > 0.0 {
                            target.clamp(0.0, snapshot.duration)
                        } else {
                            target.max(0.0)
                        };
                        if let Ok(mut b) = output.shared.lock() {
                            b.samples.clear();
                        }
                        match dec.seek(clamped) {
                            Ok(pos) => {
                                snapshot.position = pos;
                                snapshot.error.clear();
                            }
                            Err(err) => snapshot.error = err.to_string(),
                        }
                        sleep.retarget(&snapshot.chapters, snapshot.position, false);
                        sleep.show(&mut snapshot);
                        emit(&snapshot, &events, &media_controls);
                    }
                }
                PlaybackCommand::Skip(delta) => {
                    if let Some(dec) = decoder.as_mut() {
                        let target = (snapshot.position + delta).max(0.0);
                        let clamped = if snapshot.duration > 0.0 {
                            target.min(snapshot.duration)
                        } else {
                            target
                        };
                        if let Ok(mut b) = output.shared.lock() {
                            b.samples.clear();
                        }
                        if let Ok(pos) = dec.seek(clamped) {
                            snapshot.position = pos;
                        }
                        sleep.retarget(&snapshot.chapters, snapshot.position, false);
                        sleep.show(&mut snapshot);
                        emit(&snapshot, &events, &media_controls);
                    }
                }
                PlaybackCommand::SetSkipOutro(seconds) => skip_outro = seconds.max(0.),
                PlaybackCommand::SetSpeed(rate) => {
                    let clamped = rate.clamp(0.5, 3.0);
                    snapshot.speed = clamped;
                    if let Some(dec) = decoder.as_mut() {
                        dec.set_speed(clamped);
                    }
                    emit(&snapshot, &events, &media_controls);
                }
                PlaybackCommand::SetAudioSettings(settings) => {
                    if let Some(dec) = decoder.as_mut() {
                        dec.set_audio_settings(&settings);
                    }
                }
                PlaybackCommand::SetSleep(mode) => {
                    sleep.set(mode, &snapshot.chapters, snapshot.position);
                    sleep.show(&mut snapshot);
                    emit(&snapshot, &events, &media_controls);
                }
                PlaybackCommand::JumpChapter(index) => {
                    if let Some(ch) = snapshot.chapters.get(index)
                        && let Some(dec) = decoder.as_mut()
                    {
                        if let Ok(mut b) = output.shared.lock() {
                            b.samples.clear();
                        }
                        if let Ok(pos) = dec.seek(ch.start) {
                            snapshot.position = pos;
                        }
                        sleep.retarget(&snapshot.chapters, snapshot.position, false);
                        sleep.show(&mut snapshot);
                        emit(&snapshot, &events, &media_controls);
                    }
                }
            }
        }

        if !snapshot.playing {
            continue;
        }

        // Check timed sleep expiration.
        if let Some(deadline) = sleep.deadline
            && Instant::now() >= deadline
        {
            sleep = SleepTimer::default();
            sleep.show(&mut snapshot);
            snapshot.playing = false;
            if let Ok(mut b) = output.shared.lock() {
                b.playing = false;
            }
            emit(&snapshot, &events, &media_controls);
            continue;
        }

        // Keep output buffer topped up (~0.5 s stereo ahead).
        let target_samples = output.sample_rate as usize;
        let current_buffered = output.shared.lock().map(|b| b.samples.len()).unwrap_or(0);

        if output._stream.is_none() {
            // Headless / muted virtual clock: drain decoded frames at real-time pace.
            let elapsed = last_virtual_tick.elapsed();
            if elapsed >= Duration::from_millis(20) {
                last_virtual_tick = Instant::now();
                let consume = ((elapsed.as_secs_f64() * output.sample_rate as f64) as usize) * 2;
                if let Ok(mut b) = output.shared.lock() {
                    let n = consume.min(b.samples.len());
                    b.samples.drain(..n);
                }
            }
        }

        // End of Chapter: decode nothing past the boundary, let what is
        // already buffered play out, then pause there.
        if let Some(at) = sleep.chapter_end
            && snapshot.position >= at
        {
            if current_buffered == 0 {
                sleep = SleepTimer::default();
                sleep.show(&mut snapshot);
                snapshot.playing = false;
                if let Ok(mut b) = output.shared.lock() {
                    b.playing = false;
                }
                emit(&snapshot, &events, &media_controls);
            } else {
                thread::sleep(Duration::from_millis(5));
            }
            continue;
        }

        if current_buffered < target_samples
            && let Some(dec) = decoder.as_mut()
        {
            decode_scratch.clear();
            // Use the usual drain/end event so queue advance and Sleep still agree.
            let reached_outro = skip_outro > 0.
                && snapshot.duration > 0.
                && snapshot.position >= snapshot.duration - skip_outro;
            let decoded = if reached_outro {
                Ok(false)
            } else {
                dec.decode_next_into(&mut decode_scratch)
            };
            match decoded {
                Ok(true) => {
                    snapshot.position = dec.position_seconds();
                    if let Ok(mut b) = output.shared.lock() {
                        b.samples.extend(decode_scratch.iter().copied());
                    }
                }
                Ok(false) => {
                    // Wait until buffered audio drains before signaling end-of-track.
                    if current_buffered == 0 {
                        snapshot.playing = false;
                        if let Ok(mut b) = output.shared.lock() {
                            b.playing = false;
                        }
                        // Ending inside the Chapter that was to end counts too.
                        let ended_sleep = sleep.episode_end || sleep.chapter_end.is_some();
                        if ended_sleep {
                            sleep = SleepTimer::default();
                            sleep.show(&mut snapshot);
                        }
                        emit(&snapshot, &events, &media_controls);
                        let _ = events.try_send(PlaybackEvent::TrackEnded {
                            episode_id: snapshot.episode_id.clone(),
                            playlist_id: snapshot.playlist_id.clone(),
                            sleep_at_end: ended_sleep,
                        });
                        continue;
                    }
                    thread::sleep(Duration::from_millis(5));
                }
                Err(err) => {
                    snapshot.playing = false;
                    snapshot.error = err.to_string();
                    if let Ok(mut b) = output.shared.lock() {
                        b.playing = false;
                    }
                    emit(&snapshot, &events, &media_controls);
                    continue;
                }
            }
        } else {
            thread::sleep(Duration::from_millis(15));
        }

        if last_emit.elapsed() >= Duration::from_millis(200) {
            last_emit = Instant::now();
            sleep.show(&mut snapshot);
            emit(&snapshot, &events, &media_controls);
        }
    }
}

#[cfg(test)]
#[allow(clippy::panic)]
mod tests {
    use super::*;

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
