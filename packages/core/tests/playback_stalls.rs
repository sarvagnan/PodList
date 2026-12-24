//! The headless engine against hosts on this machine that stop sending, fail or
//! change their audio while it plays. No command may wait for them, and none of it
//! may count as the end of the Episode.
#![cfg(feature = "playback")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use podlist_core::domain::playback_session::{PlaybackObservation, PlaybackSession};
use podlist_core::domain::types::{Chapter, EnhanceSpeech, ResolvedAudioSettings, TrimSilence};
use podlist_core::playback::engine::PlaybackSnapshot;
use podlist_core::playback::stream::{StreamCache, StreamControl, StreamRequest};
use podlist_core::playback::{
    AudioInput, AudioTrack, PlaybackCommand, PlaybackEngine, PlaybackEvent, SleepMode,
};
use std::cell::RefCell;
use std::io::{self, BufRead, BufReader, ErrorKind, Read, Seek, SeekFrom, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const RATE: usize = 8_000;
/// Bytes of audio per second.
const SECOND: usize = RATE * 2;
const CHUNK: usize = 64 * 1024;
/// Frames in a decoded packet.
const PACKET: usize = 1_152;
/// Where the last packet that is all in the first chunk ends.
const FIRST_CHUNK: f64 = ((CHUNK - 44) / 2 / PACKET * PACKET) as f64 / RATE as f64;
/// For answers to commands. A read that waits for a silent host takes 30 seconds. This
/// leaves room for a busy machine and is still far from that.
const AT_ONCE: Duration = Duration::from_secs(3);
/// For audio, with one recovery of the stream itself, which retries twice.
const SOON: Duration = Duration::from_secs(15);
/// For what takes many requests in a row. A machine can take seconds to connect to
/// itself, and none of these tests is about that.
const EVENTUALLY: Duration = Duration::from_secs(60);

/// A quiet tone in 16-bit mono.
fn wav(seconds: usize) -> Vec<u8> {
    let data = (seconds * SECOND) as u32;
    let mut out = b"RIFF".to_vec();
    out.extend((36 + data).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend([1u16, 1].map(u16::to_le_bytes).concat());
    let rates = [RATE as u32, SECOND as u32];
    out.extend(rates.map(u32::to_le_bytes).concat());
    out.extend([2u16, 16].map(u16::to_le_bytes).concat());
    out.extend(b"data");
    out.extend(data.to_le_bytes());
    // The changing host builds a fresh file inside each timed request. Repeat
    // one period in bulk to keep debug fixture generation off the critical path.
    let period: Vec<_> = (0..40i16).flat_map(|i| (i * 50).to_le_bytes()).collect();
    out.extend_from_slice(&period.repeat(seconds * RATE / 40));
    out
}

/// Silent MPEG-1 Layer III at 44.1 kHz and 128 kbps.
fn mp3(frames: usize) -> Vec<u8> {
    let mut out = Vec::new();
    for _ in 0..frames {
        let start = out.len();
        out.extend_from_slice(&[0xFF, 0xFB, 9 << 4, 0xC4]);
        out.resize(start + 144 * 128_000 / 44_100, 0);
    }
    out
}

#[derive(Clone)]
struct Serving {
    audio: Arc<Vec<u8>>,
    version: usize,
    /// Answer with this status instead.
    refuse: Option<&'static str>,
    /// Send nothing from this byte of the file on, not even headers when it is 0.
    /// Requests keep the limit they began with until `release`.
    until: usize,
    /// Every request finds a file that is one second longer.
    growing: bool,
    /// Every request finds another validator and other audio of the same length.
    replacing: bool,
    /// More bytes at the end than the audio has, to be too large for memory.
    padding: usize,
    /// Ignore `Range` and send all of it.
    whole: bool,
    /// Hang up after this much of a whole file.
    cut: Option<usize>,
    /// Before every 16 KiB of a whole file.
    pace: Duration,
}

/// Counts requests that wait, for as long as their client does.
#[derive(Default)]
struct Waiting {
    now: AtomicUsize,
    most: AtomicUsize,
}

impl Waiting {
    fn enter(&self) -> impl Drop + '_ {
        struct Leave<'a>(&'a Waiting);
        impl Drop for Leave<'_> {
            fn drop(&mut self) {
                self.0.now.fetch_sub(1, SeqCst);
            }
        }
        let now = self.now.fetch_add(1, SeqCst) + 1;
        self.most.fetch_max(now, SeqCst);
        Leave(self)
    }
}

/// Serves ranges of one file.
struct Host {
    url: String,
    serving: Arc<Mutex<Serving>>,
    /// Raised to let waiting requests go on, or hang up.
    released: Arc<AtomicUsize>,
    hung_up: Arc<AtomicUsize>,
    count: Arc<AtomicUsize>,
    /// Requests without a `Range`.
    wholes: Arc<AtomicUsize>,
    waiting: Arc<Waiting>,
}

impl Host {
    fn new(audio: Vec<u8>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let host = Self {
            url: format!("http://{}/episode.wav", listener.local_addr().unwrap()),
            serving: Arc::new(Mutex::new(Serving {
                audio: Arc::new(audio),
                version: 1,
                refuse: None,
                until: usize::MAX,
                growing: false,
                replacing: false,
                padding: 0,
                whole: false,
                cut: None,
                pace: Duration::ZERO,
            })),
            released: Arc::default(),
            hung_up: Arc::default(),
            count: Arc::default(),
            wholes: Arc::default(),
            waiting: Arc::default(),
        };
        let serving = host.serving.clone();
        let (released, hung_up) = (host.released.clone(), host.hung_up.clone());
        let count = host.count.clone();
        let (wholes, waiting) = (host.wholes.clone(), host.waiting.clone());
        thread::spawn(move || {
            for stream in listener.incoming() {
                let number = count.fetch_add(1, SeqCst) + 1;
                let mut serving = serving.lock().unwrap().clone();
                if serving.growing {
                    serving.version = number;
                    serving.audio = Arc::new(wav(100 + number));
                }
                if serving.replacing {
                    serving.version = number;
                    let audio = Arc::make_mut(&mut serving.audio);
                    audio[44..].fill(number as u8);
                }
                let (released, hung_up) = (released.clone(), hung_up.clone());
                let (wholes, waiting) = (wholes.clone(), waiting.clone());
                // The client may leave at any time.
                thread::spawn(move || {
                    let stream = stream.unwrap();
                    let _ = answer(
                        stream, number, &serving, &released, &hung_up, &wholes, &waiting,
                    );
                });
            }
        });
        host
    }

    fn set(&self, change: impl FnOnce(&mut Serving)) {
        change(&mut self.serving.lock().unwrap());
    }

    fn count(&self) -> usize {
        self.count.load(SeqCst)
    }

    /// Requests that wait go on, and new ones don't wait.
    fn release(&self) {
        self.set(|s| s.until = usize::MAX);
        self.released.store(self.count(), SeqCst);
    }

    /// Requests that wait break, and new ones don't wait.
    fn hang_up(&self) {
        self.set(|s| s.until = usize::MAX);
        self.hung_up.store(self.count(), SeqCst);
    }

    fn change(&self, audio: Vec<u8>) {
        self.set(|s| {
            s.audio = Arc::new(audio);
            s.version += 1;
        });
    }

    fn wholes(&self) -> usize {
        self.wholes.load(SeqCst)
    }

    /// Every request that waits was let go of by its client.
    fn until_let_go(&self) {
        let deadline = Instant::now() + AT_ONCE;
        while self.waiting.now.load(SeqCst) > 0 {
            assert!(Instant::now() < deadline, "a request was left open");
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn request(&self, dir: &Dir) -> StreamRequest {
        let cache = StreamCache::with_free_space(dir.0.join("streams"), |_| Some(10 << 30));
        StreamRequest::new(self.url.clone(), None, None, cache)
    }
}

fn answer(
    mut stream: TcpStream,
    number: usize,
    serving: &Serving,
    released: &AtomicUsize,
    hung_up: &AtomicUsize,
    wholes: &AtomicUsize,
    waiting: &Waiting,
) -> io::Result<()> {
    let audio = &serving.audio;
    let total = audio.len() + serving.padding;
    let mut range = 0..total;
    let mut ranged = false;
    let mut lines = BufReader::new(stream.try_clone()?).lines();
    loop {
        // One that was dropped before its request isn't a request for the whole file.
        let line = lines.next().ok_or(ErrorKind::UnexpectedEof)??;
        let line = line.to_ascii_lowercase();
        if line.is_empty() {
            break;
        }
        if let Some((from, to)) = line
            .strip_prefix("range: bytes=")
            .and_then(|range| range.split_once('-'))
        {
            let end: usize = to.parse().unwrap();
            range = from.parse().unwrap()..(end + 1).min(total);
            ranged = true;
        }
    }
    if !ranged {
        wholes.fetch_add(1, SeqCst);
    }
    let socket = stream.try_clone()?;
    let wait = || {
        let _waiting = waiting.enter();
        while released.load(SeqCst) < number {
            if hung_up.load(SeqCst) >= number {
                return Err(io::Error::from(ErrorKind::ConnectionAborted));
            }
            socket.set_nonblocking(true)?;
            let gone = match socket.peek(&mut [0]) {
                Ok(read) => read == 0,
                Err(error) => error.kind() != ErrorKind::WouldBlock,
            };
            socket.set_nonblocking(false)?;
            if gone {
                return Err(ErrorKind::ConnectionReset.into());
            }
            thread::sleep(Duration::from_millis(2));
        }
        Ok(())
    };
    if serving.until == 0 {
        wait()?;
    }
    if let Some(status) = serving.refuse {
        return write!(
            stream,
            "HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        );
    }
    if !ranged || serving.whole {
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Length: {total}\r\nETag: \"{}\"\r\n\
             Connection: close\r\n\r\n",
            serving.version,
        )?;
        for piece in audio[..serving.cut.unwrap_or(audio.len())].chunks(16 * 1024) {
            thread::sleep(serving.pace);
            stream.write_all(piece)?;
        }
        return Ok(());
    }
    if range.start >= total {
        return write!(
            stream,
            "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{total}\r\n\
             Content-Length: 0\r\nConnection: close\r\n\r\n"
        );
    }
    write!(
        stream,
        "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {}-{}/{total}\r\n\
         Content-Length: {}\r\nETag: \"{}\"\r\nConnection: close\r\n\r\n",
        range.start,
        range.end - 1,
        range.len(),
        serving.version,
    )?;
    let bytes = |range: std::ops::Range<usize>| -> Vec<u8> {
        range
            .map(|at| audio.get(at).copied().unwrap_or(0))
            .collect()
    };
    let now = serving.until.clamp(range.start, range.end);
    stream.write_all(&bytes(range.start..now))?;
    if now < range.end {
        wait()?;
    }
    stream.write_all(&bytes(now..range.end))
}

struct Dir(PathBuf);

impl Dir {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let name = format!(
            "podlist-stalls-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, SeqCst)
        );
        let dir = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Player {
    engine: PlaybackEngine,
    events: async_channel::Receiver<PlaybackEvent>,
    /// The number of the last command.
    sent: u64,
    /// The seeks given, and everything heard.
    seeks: Vec<(u64, f64)>,
    heard: RefCell<Vec<PlaybackSnapshot>>,
    dir: Dir,
}

impl Drop for Player {
    fn drop(&mut self) {
        self.engine.send(PlaybackCommand::Shutdown);
    }
}

impl Player {
    fn new() -> Self {
        let (engine, events) = PlaybackEngine::spawn_headless(true);
        Self {
            engine,
            events,
            sent: 0,
            seeks: Vec::new(),
            heard: RefCell::default(),
            dir: Dir::new(),
        }
    }

    fn send(&mut self, command: PlaybackCommand) {
        let target = match command {
            PlaybackCommand::Seek(target) => Some(target),
            _ => None,
        };
        self.sent = self.engine.send(command);
        self.seeks.extend(target.map(|target| (self.sent, target)));
    }

    fn hear(&self) -> Option<PlaybackEvent> {
        let event = self.events.try_recv().ok()?;
        if let PlaybackEvent::Snapshot(s) = &event {
            self.heard.borrow_mut().push(s.clone());
        }
        Some(event)
    }

    /// What a session makes of everything heard so far.
    fn session(&self) -> PlaybackSession {
        let mut session = PlaybackSession::new("a", "q", 0.0, 1.0, None, None);
        session.play(0);
        session.load_sent(1);
        let mut seeks = self.seeks.iter().peekable();
        for (at, s) in self.heard.borrow().iter().enumerate() {
            while let Some((number, target)) = seeks.next_if(|seek| seek.0 <= s.command) {
                session.seek(at as i64, *target);
                session.seek_sent(*number);
            }
            session.observe_after(
                at as i64,
                s.command,
                &PlaybackObservation {
                    episode_id: &s.episode_id,
                    playlist_id: &s.playlist_id,
                    position: s.position,
                    duration: Some(s.duration),
                    approximate: s.remaining_approximate,
                    playing: s.playing,
                    buffering: s.buffering,
                    failed: !s.error.is_empty(),
                },
            );
        }
        session
    }

    /// The session stopped at `position` too, can play on and has not finished.
    fn assert_stopped(&self, position: f64) {
        let session = self.session();
        assert!(!session.is_playing() && !session.load_failed() && !session.is_finished());
        assert!((session.position() - position).abs() < 1e-6);
    }

    fn load(&mut self, id: &str, input: AudioInput, start: f64, chapters: &[f64]) {
        self.send(PlaybackCommand::Load(Box::new(AudioTrack {
            episode_id: id.into(),
            playlist_id: "q".into(),
            title: String::new(),
            podcast: String::new(),
            artwork_url: String::new(),
            input,
            start_position: start,
            duration_hint: None,
            speed: 1.0,
            skip_outro: 0.0,
            audio_settings: ResolvedAudioSettings {
                trim_silence: TrimSilence::Off,
                normalize_volume: false,
                enhance_speech: EnhanceSpeech::Off,
                mono_audio: false,
                volume_boost: false,
            },
            chapters: chapters
                .iter()
                .map(|&start| Chapter {
                    start,
                    title: String::new(),
                    artwork: None,
                    url: None,
                })
                .collect(),
            autoplay: true,
        })));
    }

    fn stream(&mut self, host: &Host, start: f64) -> StreamControl {
        self.stream_with(host, start, &[])
    }

    fn stream_with(&mut self, host: &Host, start: f64, chapters: &[f64]) -> StreamControl {
        let request = host.request(&self.dir);
        let control = request.control();
        let hint = Some("wav".into());
        self.load("a", AudioInput::Stream { request, hint }, start, chapters);
        control
    }

    /// The next snapshot that `wanted` accepts since the last command. The Episode must
    /// not end meanwhile, nor say an error that `wanted` doesn't want.
    fn until(
        &self,
        what: &str,
        limit: Duration,
        wanted: impl Fn(&PlaybackSnapshot) -> bool,
    ) -> PlaybackSnapshot {
        self.until_with_warning(what, limit, "", wanted)
    }

    fn until_with_warning(
        &self,
        what: &str,
        limit: Duration,
        warning: &str,
        wanted: impl Fn(&PlaybackSnapshot) -> bool,
    ) -> PlaybackSnapshot {
        let deadline = Instant::now() + limit;
        let mut last = None;
        while Instant::now() < deadline {
            match self.hear() {
                Some(PlaybackEvent::Snapshot(s)) => {
                    if s.command >= self.sent {
                        if wanted(&s) {
                            return s;
                        }
                        if !s.error.is_empty() {
                            assert_eq!(s.error, warning, "waiting for {what}");
                        }
                    }
                    last = Some(s);
                }
                Some(ended) => panic!("{ended:?} while waiting for {what}"),
                None => thread::sleep(Duration::from_millis(2)),
            }
        }
        panic!("waiting for {what}, last {last:?}");
    }

    /// Everything said during this time, none of which may be an end.
    fn listen(&self, time: Duration) -> Vec<PlaybackSnapshot> {
        thread::sleep(time);
        std::iter::from_fn(|| self.hear())
            .map(|event| match event {
                PlaybackEvent::Snapshot(s) => s,
                ended => panic!("{ended:?}"),
            })
            .collect()
    }

    /// A busy machine may also buffer for a moment before it gets to `from`.
    fn until_stalled(&self, from: f64) -> PlaybackSnapshot {
        self.until("the stall", EVENTUALLY, |s| {
            s.playing && s.buffering && s.position >= from - 0.02
        })
    }

    fn until_playing(&self, from: f64) -> PlaybackSnapshot {
        self.until("playback", SOON, |s| {
            s.playing && !s.buffering && s.position >= from
        })
    }

    /// Whether the Episode ended to sleep.
    fn end(&self) -> (PlaybackSnapshot, bool) {
        let deadline = Instant::now() + SOON;
        let mut last = PlaybackSnapshot::default();
        while Instant::now() < deadline {
            match self.hear() {
                Some(PlaybackEvent::Snapshot(s)) => last = s,
                Some(PlaybackEvent::TrackEnded { sleep_at_end, .. }) => {
                    return (last, sleep_at_end);
                }
                None => thread::sleep(Duration::from_millis(2)),
            }
        }
        panic!("no end after {last:?}");
    }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.02
}

/// Plays into a stall right after the first chunk.
fn stalled(chapters: &[f64]) -> (Host, Player, StreamControl) {
    let host = Host::new(wav(120));
    host.set(|s| s.until = CHUNK);
    let mut player = Player::new();
    let control = player.stream_with(&host, FIRST_CHUNK - 0.6, chapters);
    let seen = player.until_stalled(FIRST_CHUNK);
    assert!(close(seen.position, FIRST_CHUNK), "{seen:?}");
    assert!(control.loaded().unwrap().waiting);
    (host, player, control)
}

#[test]
fn a_stall_is_buffering_at_the_heard_position_and_then_plays_on() {
    let (host, player, _) = stalled(&[]);
    for seen in player.listen(Duration::from_millis(700)) {
        assert!(seen.playing && seen.buffering, "{seen:?}");
        assert!(close(seen.position, FIRST_CHUNK), "{seen:?}");
    }
    assert_eq!(host.count(), 1);
    host.release();
    let mut last = FIRST_CHUNK;
    let first = player.until("audio", AT_ONCE, |s| !s.buffering);
    assert!(first.playing && first.position < last + 0.3, "{first:?}");
    // Nothing is skipped or heard twice.
    for seen in player.listen(Duration::from_millis(900)) {
        assert!(seen.playing && !seen.buffering, "{seen:?}");
        assert!(seen.position >= last - 0.02 && seen.position < last + 0.5);
        last = seen.position;
    }
    assert!(last > FIRST_CHUNK + 0.4, "{last}");
}

#[test]
fn the_position_is_said_before_buffering_is() {
    let host = Host::new(wav(120));
    host.set(|s| s.until = CHUNK);
    let mut player = Player::new();
    player.stream(&host, FIRST_CHUNK - 0.6);
    player.until_playing(0.0);
    let said = player.listen(Duration::from_millis(1_500));
    let stall = said.iter().rposition(|s| !s.buffering).unwrap();
    assert!(said[stall].playing && close(said[stall].position, FIRST_CHUNK));
    assert!(stall + 1 < said.len());
}

#[test]
fn a_pause_in_a_stall_is_immediate_and_playing_again_continues() {
    let (host, mut player, _) = stalled(&[]);
    player.send(PlaybackCommand::Pause);
    let seen = player.until("the pause", AT_ONCE, |s| !s.playing);
    assert!(!seen.buffering && close(seen.position, FIRST_CHUNK));
    player.send(PlaybackCommand::SetSpeed(1.5));
    player.until("the speed", AT_ONCE, |s| s.speed == 1.5);
    host.release();
    for seen in player.listen(Duration::from_millis(500)) {
        assert!(!seen.playing && close(seen.position, FIRST_CHUNK));
    }
    player.send(PlaybackCommand::Toggle);
    let seen = player.until_playing(0.0);
    assert!(seen.position < FIRST_CHUNK + 0.3, "{seen:?}");
    player.until_playing(FIRST_CHUNK + 0.5);
}

#[test]
fn a_seek_leaves_a_stalled_request_behind() {
    let (host, mut player, control) = stalled(&[]);
    // Only the request that stalled stays stuck.
    host.set(|s| s.until = usize::MAX);
    player.send(PlaybackCommand::Seek(60.0));
    let seen = player.until("the seek", AT_ONCE, |s| s.position > 59.0);
    assert!((59.8..60.2).contains(&seen.position), "{seen:?}");
    let seen = player.until("audio", SOON, |s| s.playing && !s.buffering);
    assert!(seen.position < 61.0);
    player.until_playing(60.5);
    // The same control describes the stream that plays now.
    assert!(!control.loaded().unwrap().waiting);
    host.release();
    let last = player.listen(Duration::from_millis(400)).pop().unwrap();
    assert!((60.5..63.0).contains(&last.position), "{last:?}");
}

#[test]
fn every_seek_is_answered_while_nothing_arrives() {
    let (host, mut player, _) = stalled(&[]);
    for round in 0..12 {
        let target = 20.0 + round as f64 * 5.0;
        player.send(PlaybackCommand::Seek(target));
        let seen = player.until("the seek", AT_ONCE, |s| s.position == target);
        assert!(seen.playing && seen.buffering, "{seen:?}");
        thread::sleep(Duration::from_millis(200));
    }
    // One stalled, and only a few were left behind.
    assert!(host.count() <= 8, "{}", host.count());
    player.send(PlaybackCommand::Skip(5.0));
    player.until("the skip", AT_ONCE, |s| s.position == 80.0);
    player.send(PlaybackCommand::Pause);
    player.until("the pause", AT_ONCE, |s| !s.playing);
    player.send(PlaybackCommand::Play);
    host.release();
    let seen = player.until_playing(0.0);
    assert!((79.8..81.0).contains(&seen.position), "{seen:?}");
}

/// As [`stalled`], with or without a cache, where new requests get nothing at all.
fn silent(cached: bool) -> (Host, Player) {
    let host = Host::new(wav(120));
    host.set(|s| s.until = CHUNK);
    let mut player = Player::new();
    if cached {
        player.stream(&host, FIRST_CHUNK - 0.6);
    } else {
        let input = AudioInput::RemoteUrl {
            url: host.url.clone(),
            bearer: None,
            hint: Some("wav".into()),
        };
        player.load("a", input, FIRST_CHUNK - 0.6, &[]);
    }
    player.until_playing(0.0);
    host.set(|s| s.until = 0);
    player.until_stalled(FIRST_CHUNK);
    (host, player)
}

/// More than may be left behind at once, each long enough to get stuck.
fn seek_into_silence(player: &mut Player) {
    for round in 0..8 {
        let target = 20.0 + round as f64 * 5.0;
        player.send(PlaybackCommand::Seek(target));
        let seen = player.until("the seek", AT_ONCE, |s| s.position == target);
        assert!(seen.playing && seen.buffering, "{seen:?}");
        thread::sleep(Duration::from_millis(250));
    }
}

#[test]
fn the_latest_of_many_seeks_plays_while_the_requests_before_it_stall() {
    for cached in [true, false] {
        let (host, mut player) = silent(cached);
        seek_into_silence(&mut player);
        // Requests made until now never get an answer.
        host.set(|s| s.until = usize::MAX);
        let asked = Instant::now();
        player.send(PlaybackCommand::Seek(90.0));
        // Waiting for one of them would take 30 seconds or more.
        let seen = player.until("audio", SOON, |s| s.playing && !s.buffering);
        println!("cached {cached}: audio after {:?}", asked.elapsed());
        assert!((89.8..91.0).contains(&seen.position), "{cached} {seen:?}");
        host.until_let_go();
        let most = host.waiting.most.load(SeqCst);
        assert!(most <= 4, "{cached}: {most} at once");
        assert!(host.count() <= 24, "{cached}: {}", host.count());
        // Nothing that was left behind says anything about what plays now.
        for seen in player.listen(Duration::from_millis(700)) {
            assert!(seen.playing && !seen.buffering && seen.error.is_empty());
            assert!((89.8..93.0).contains(&seen.position), "{cached} {seen:?}");
        }
    }
}

#[test]
fn commands_stay_immediate_after_many_seeks_into_silence() {
    for cached in [true, false] {
        let (host, mut player) = silent(cached);
        seek_into_silence(&mut player);
        player.send(PlaybackCommand::Pause);
        let seen = player.until("the pause", AT_ONCE, |s| !s.playing);
        assert_eq!(seen.position, 55.0);
        player.send(PlaybackCommand::Play);
        player.until("the wait", AT_ONCE, |s| s.playing && s.buffering);
        if cached {
            player.send(PlaybackCommand::Stop);
            player.until("the stop", AT_ONCE, |s| s.episode_id.is_empty());
            host.until_let_go();
        }
        let next = AudioInput::Memory {
            bytes: wav(30),
            hint: Some("wav".into()),
        };
        player.load("b", next, 10.0, &[]);
        let seen = player.until("the next track", AT_ONCE, |s| s.playing && !s.buffering);
        assert_eq!(seen.episode_id, "b");
        host.until_let_go();
    }
}

#[test]
fn a_reader_lets_go_of_the_request_it_leaves() {
    let host = Host::new(wav(120));
    host.set(|s| s.until = 8 * CHUNK);
    let dir = Dir::new();
    let request = host.request(&dir);
    let control = request.control();
    let mut source = request.open().unwrap();
    // The request that loads ahead.
    let deadline = Instant::now() + SOON;
    while host.waiting.now.load(SeqCst) == 0 {
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(5));
    }
    host.set(|s| s.until = usize::MAX);
    source.seek(SeekFrom::Start(20 * CHUNK as u64)).unwrap();
    source.read_exact(&mut [0; 100]).unwrap();
    host.until_let_go();
    // The same stream goes on.
    source.seek(SeekFrom::Start(0)).unwrap();
    source.read_exact(&mut vec![0; 25 * CHUNK]).unwrap();
    assert!(control.loaded().is_some());
}

#[test]
fn seeks_past_what_arrived_keep_the_one_response_of_a_host_without_ranges() {
    let host = Host::new(wav(120));
    // All of it takes seven seconds.
    host.set(|s| (s.whole, s.pace) = (true, Duration::from_millis(60)));
    let mut player = Player::new();
    let control = player.stream(&host, 0.0);
    player.until_playing(0.1);
    for target in [70.0, 80.0, 90.0, 100.0, 110.0] {
        player.send(PlaybackCommand::Seek(target));
        // It lands on a packet at once, and waits for the audio there.
        player.until("the seek", AT_ONCE, |s| {
            s.playing && s.buffering && (s.position - target).abs() < 0.2
        });
        thread::sleep(Duration::from_millis(200));
    }
    let seen = player.until("audio", EVENTUALLY, |s| s.playing && !s.buffering);
    assert!((109.8..111.0).contains(&seen.position), "{seen:?}");
    assert_eq!(host.count(), 1);
    assert_eq!(control.loaded().unwrap().total, wav(120).len() as u64);
}

#[test]
fn another_track_replaces_a_stalled_one_at_once() {
    for opening in [false, true] {
        let host = Host::new(wav(120));
        host.set(|s| s.until = if opening { 0 } else { CHUNK });
        let mut player = Player::new();
        let control = player.stream(&host, FIRST_CHUNK - 0.3);
        if opening {
            player.until("the opening", AT_ONCE, |s| s.buffering && !s.playing);
            thread::sleep(Duration::from_millis(200));
        } else {
            player.until_stalled(FIRST_CHUNK);
        }
        let next = AudioInput::Memory {
            bytes: wav(30),
            hint: Some("wav".into()),
        };
        player.load("b", next, 10.0, &[]);
        let seen = player.until("the next track", AT_ONCE, |s| s.playing);
        assert_eq!((seen.episode_id.as_str(), seen.duration), ("b", 30.0));
        assert!(control.loaded().is_none());
        // Whatever the old one still says is not about this one.
        host.hang_up();
        for seen in player.listen(Duration::from_millis(500)) {
            assert!(seen.playing && !seen.buffering && seen.error.is_empty());
            assert!(seen.episode_id == "b" && seen.position >= 9.8);
        }
    }
}

#[test]
fn stopping_ends_a_stalled_stream() {
    let (host, mut player, control) = stalled(&[]);
    player.send(PlaybackCommand::Stop);
    let seen = player.until("the stop", AT_ONCE, |s| !s.playing);
    assert_eq!(seen.episode_id, "");
    assert!(control.loaded().is_none());
    host.release();
    assert!(player.listen(Duration::from_millis(300)).is_empty());
    assert_eq!(host.count(), 1);
}

#[test]
fn an_engine_without_handles_leaves_a_stalled_stream() {
    let host = Host::new(wav(120));
    host.set(|s| s.until = 0);
    let mut player = Player::new();
    let control = player.stream(&host, 0.0);
    player.send(PlaybackCommand::Pause);
    player.until("the pause", AT_ONCE, |s| s.buffering && !s.playing);
    let (engine, events) = PlaybackEngine::spawn_headless(true);
    let (engine, _) = (std::mem::replace(&mut player.engine, engine), events);
    drop(engine);
    let deadline = Instant::now() + AT_ONCE;
    while !player.events.is_closed() {
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(5));
    }
    assert!(control.loaded().is_none());
}

#[test]
fn what_is_asked_while_opening_holds_once_it_is_open() {
    let host = Host::new(wav(120));
    host.set(|s| s.until = 0);
    let mut player = Player::new();
    player.stream(&host, 30.0);
    player.send(PlaybackCommand::Pause);
    let seen = player.until("the pause", AT_ONCE, |_| true);
    assert!(seen.buffering && !seen.playing && seen.position == 30.0);
    player.send(PlaybackCommand::Seek(50.0));
    let seen = player.until("the seek", AT_ONCE, |s| s.position == 50.0);
    assert!(seen.buffering && !seen.playing);
    host.release();
    // Being there takes the audio that is there.
    let seen = player.until("the audio", SOON, |s| !s.buffering);
    assert!(!seen.playing && (49.8..=50.0).contains(&seen.position));
    assert_eq!(seen.duration, 120.0);
    player.send(PlaybackCommand::Play);
    player.until_playing(50.3);
}

#[test]
fn a_timed_sleep_ends_a_stall() {
    let (host, mut player, _) = stalled(&[]);
    player.send(PlaybackCommand::SetSleep(Some(SleepMode::AfterSeconds(
        1.0,
    ))));
    player.until("the timer", AT_ONCE, |s| s.sleep_active && s.buffering);
    let seen = player.until("sleep", AT_ONCE, |s| !s.playing);
    assert!(!seen.buffering && !seen.sleep_active, "{seen:?}");
    host.release();
    assert!(player.listen(Duration::from_millis(300)).is_empty());
}

#[test]
fn a_chapter_to_sleep_at_survives_a_stall_and_a_new_version() {
    let boundary = FIRST_CHUNK + 0.3;
    for changes in [false, true] {
        let (host, mut player, _) = stalled(&[0.0, boundary, 60.0]);
        player.send(PlaybackCommand::SetSleep(Some(SleepMode::ChapterEnd)));
        // Less than the lead with which the next Chapter counts as playing.
        player.send(PlaybackCommand::Seek(FIRST_CHUNK - 0.3));
        player.until("the seek", SOON, |s| s.position < FIRST_CHUNK - 0.2);
        if changes {
            host.change(wav(100));
            host.hang_up();
        } else {
            host.release();
        }
        let seen = player.until("sleep", SOON, |s| !s.playing);
        assert!(close(seen.position, boundary), "{changes} {seen:?}");
        assert!(!seen.sleep_active);
    }
}

#[test]
fn a_new_version_continues_where_the_old_one_was_heard() {
    let (host, mut player, control) = stalled(&[]);
    player.send(PlaybackCommand::SetSleep(Some(SleepMode::EpisodeEnd)));
    host.change(wav(100));
    host.hang_up();
    let seen = player.until("the new version", SOON, |s| s.duration == 100.0);
    assert!((FIRST_CHUNK - 0.2..FIRST_CHUNK + 0.2).contains(&seen.position));
    let seen = player.until_playing(FIRST_CHUNK + 0.4);
    assert_eq!(
        (seen.duration, seen.sleep),
        (100.0, Some(SleepMode::EpisodeEnd))
    );
    let loaded = control.loaded().unwrap();
    assert_eq!(loaded.total, wav(100).len() as u64);
    player.send(PlaybackCommand::Seek(99.5));
    let (seen, slept) = player.end();
    assert!(close(seen.position, 100.0) && slept, "{seen:?}");
}

#[test]
fn a_new_version_found_by_a_seek_opens_at_its_target() {
    let host = Host::new(wav(120));
    // Loading ahead reached this far, so the seek has to ask for the rest.
    host.set(|s| s.until = 4 * CHUNK);
    let mut player = Player::new();
    player.stream(&host, 1.0);
    player.until_playing(1.2);
    host.change(wav(110));
    host.set(|s| s.until = usize::MAX);
    player.send(PlaybackCommand::Seek(90.0));
    let seen = player.until("the new version", SOON, |s| s.duration == 110.0);
    assert!((89.8..90.2).contains(&seen.position), "{seen:?}");
    player.until_playing(90.4);
}

#[test]
fn a_new_version_that_ends_earlier_is_an_error_and_not_the_end() {
    let (host, mut player, _) = stalled(&[]);
    host.change(wav(2));
    host.hang_up();
    let gone = |s: &PlaybackSnapshot| s.error.contains("no longer reaches this position");
    let seen = player.until("the error", SOON, gone);
    assert!(!seen.playing && !seen.buffering, "{seen:?}");
    // With the new duration this Position would count as Played.
    assert!(close(seen.position, FIRST_CHUNK) && seen.duration == 120.0);
    player.assert_stopped(seen.position);
    assert!(player.listen(Duration::from_millis(300)).is_empty());

    player.send(PlaybackCommand::Play);
    let seen = player.until("the error again", SOON, gone);
    assert!(close(seen.position, FIRST_CHUNK));

    player.send(PlaybackCommand::Seek(1.0));
    let seen = player.until("the seek", SOON, |s| s.duration == 2.0);
    assert!(!seen.playing && (0.8..=1.0).contains(&seen.position));
    player.send(PlaybackCommand::Play);
    let (seen, _) = player.end();
    assert!(close(seen.position, 2.0), "{seen:?}");
}

/// Plays at 48 seconds, further than one request goes, so that no version has all of
/// what is needed. From the next request on the host does what `change` says.
fn plays_far_in(change: impl FnOnce(&mut Serving), padding: usize) -> (Host, Player, f64) {
    let host = Host::new(wav(120));
    host.set(|s| (s.until, s.padding) = (12 * CHUNK, padding));
    let mut player = Player::new();
    player.stream(&host, 48.0);
    let heard = player.until_stalled(48.5).position;
    host.set(change);
    host.hang_up();
    (host, player, heard)
}

#[test]
fn a_host_that_always_changes_plays_on_from_one_response() {
    // Another length, validator and audio each time, or only the last two.
    let changes: [fn(&mut Serving); 2] = [|s| s.growing = true, |s| s.replacing = true];
    for change in changes {
        let (host, mut player, heard) = plays_far_in(change, 0);
        let before = host.count();
        let seen = player.until("playback", EVENTUALLY, |s| {
            s.playing && !s.buffering && s.position >= heard + 0.4
        });
        assert!(seen.position < heard + 1.5, "{seen:?}");
        for seen in player.heard.borrow().iter() {
            assert!(seen.error.is_empty(), "{seen:?}");
            assert!(seen.position >= 47.5, "{seen:?}");
        }
        let requests = host.count() - before;
        assert!(requests <= 8, "{requests}");

        // All of it came from that response, so nothing else is asked for.
        let (requests, wholes) = (host.count(), host.wholes());
        player.send(PlaybackCommand::Seek(90.0));
        player.until_playing(90.3);
        player.send(PlaybackCommand::Seek(5.0));
        let seen = player.until("the seek back", SOON, |s| {
            s.playing && !s.buffering && (5.2..7.0).contains(&s.position)
        });
        assert_eq!((host.count(), host.wholes()), (requests, wholes));
        player.send(PlaybackCommand::Seek(seen.duration - 0.5));
        let (last, _) = player.end();
        assert!(close(last.position, seen.duration), "{last:?}");
    }
}

#[test]
fn a_changing_host_whose_file_is_too_large_is_opened_again_only_once() {
    let (host, mut player, heard) = plays_far_in(|s| s.growing = true, 130 << 20);
    for again in [false, true] {
        let before = host.count();
        if again {
            player.send(PlaybackCommand::Play);
        }
        let refused = |s: &PlaybackSnapshot| s.error.contains("too large");
        let seen = player.until("the error", EVENTUALLY, refused);
        assert!(!seen.playing && !seen.buffering);
        assert!(
            (heard - 0.2..=heard + 0.02).contains(&seen.position),
            "{seen:?}"
        );
        player.assert_stopped(seen.position);
        assert!(player.listen(Duration::from_millis(500)).is_empty());
        let requests = host.count() - before;
        assert!(requests <= 6, "{requests}");
        assert_eq!(host.wholes(), 0);
    }
    // Once it settles, its ranges are used again.
    host.set(|s| s.growing = false);
    player.send(PlaybackCommand::Play);
    player.until_playing(heard + 0.4);
    assert_eq!(host.wholes(), 0);
}

#[test]
fn a_changing_host_that_also_cuts_its_files_is_an_error_and_not_the_end() {
    let cut = |s: &mut Serving| (s.growing, s.cut) = (true, Some(20 * CHUNK / 2));
    let (host, mut player, heard) = plays_far_in(cut, 0);
    for again in [false, true] {
        let before = host.count();
        if again {
            player.send(PlaybackCommand::Play);
        }
        let changed = |s: &PlaybackSnapshot| s.error.contains("Audio changed on its host");
        let seen = player.until("the error", EVENTUALLY, changed);
        assert!(!seen.playing && !seen.buffering);
        assert!((heard - 0.2..=heard + 0.02).contains(&seen.position));
        player.assert_stopped(seen.position);
        assert!(player.listen(Duration::from_millis(500)).is_empty());
        let requests = host.count() - before;
        assert!(requests <= 8, "{requests}");
    }
    host.set(|s| s.cut = None);
    player.send(PlaybackCommand::Play);
    player.until_playing(heard + 0.4);
}

#[test]
fn a_host_that_fails_stops_there_and_playing_again_continues() {
    let (host, mut player, _) = stalled(&[]);
    host.set(|s| s.refuse = Some("404 Not Found"));
    host.hang_up();
    let seen = player.until("the error", SOON, |s| s.error.contains("404"));
    assert!(!seen.playing && !seen.buffering);
    player.assert_stopped(seen.position);
    assert!(close(seen.position, FIRST_CHUNK), "{seen:?}");
    host.set(|s| s.refuse = None);
    player.send(PlaybackCommand::Play);
    let seen = player.until_playing(0.0);
    assert!((FIRST_CHUNK - 0.2..FIRST_CHUNK + 0.4).contains(&seen.position));
    player.until_playing(FIRST_CHUNK + 0.5);
}

#[test]
fn a_failure_while_paused_waits_for_the_listener() {
    let (host, mut player, _) = stalled(&[]);
    player.send(PlaybackCommand::Pause);
    player.until("the pause", AT_ONCE, |s| !s.playing);
    host.set(|s| s.refuse = Some("404 Not Found"));
    host.hang_up();
    assert!(player.listen(Duration::from_millis(1_000)).is_empty());
    host.set(|s| s.refuse = None);
    player.send(PlaybackCommand::Play);
    player.until_playing(FIRST_CHUNK + 0.4);
}

#[test]
fn a_seek_the_host_refuses_says_so_and_loses_no_position() {
    for wav_audio in [true, false] {
        let host = Host::new(if wav_audio { wav(120) } else { mp3(4_600) });
        host.set(|s| s.until = 4 * CHUNK);
        let mut player = Player::new();
        let request = host.request(&player.dir);
        let hint = Some(if wav_audio { "wav" } else { "mp3" }.into());
        player.load("a", AudioInput::Stream { request, hint }, 1.0, &[]);
        player.until_playing(1.2);
        host.set(|s| (s.refuse, s.until) = (Some("404 Not Found"), 0));
        player.send(PlaybackCommand::Seek(90.0));
        player.until("the wait", SOON, |s| s.buffering && s.position > 89.0);
        host.release();
        let refused = player.until("the error", SOON, |s| s.error.contains("404"));
        assert!(refused.playing && !refused.buffering, "{refused:?}");
        assert!((1.0..4.0).contains(&refused.position), "{refused:?}");
        // Wait for actual progress. A new buffering event clears the old seek warning.
        let start = player.heard.borrow().len();
        let last = player.until_with_warning("recovery", SOON, &refused.error, |s| {
            s.playing && !s.buffering && s.position >= refused.position + 0.5
        });
        let mut buffered = false;
        for seen in &player.heard.borrow()[start..] {
            buffered |= seen.buffering;
            assert!(seen.playing && seen.position < 4.0, "{seen:?}");
            assert_eq!(seen.error, if buffered { "" } else { &refused.error });
        }
        let session = player.session();
        assert!(session.is_playing() && !session.load_failed());
        assert_eq!(session.position(), last.position);
        // Once the host has it again, the same seek gets there.
        host.set(|s| (s.refuse, s.until) = (None, usize::MAX));
        player.send(PlaybackCommand::Seek(90.0));
        player.until_playing(90.3);
    }
}

#[test]
fn an_unfinished_stream_without_a_cache_is_left_behind_too() {
    let host = Host::new(wav(120));
    host.set(|s| s.until = CHUNK);
    let mut player = Player::new();
    let input = AudioInput::RemoteUrl {
        url: host.url.clone(),
        bearer: None,
        hint: Some("wav".into()),
    };
    player.load("a", input, 2.0, &[]);
    player.until_playing(0.0);
    host.set(|s| s.until = 0);
    player.until_stalled(FIRST_CHUNK);
    host.set(|s| s.until = usize::MAX);
    player.send(PlaybackCommand::Seek(60.0));
    let seen = player.until("audio", SOON, |s| s.playing && !s.buffering);
    assert!((59.8..61.0).contains(&seen.position), "{seen:?}");
}

#[test]
fn a_seek_to_the_end_of_an_mp3_ends_it() {
    let mut player = Player::new();
    let input = AudioInput::Memory {
        bytes: mp3(400),
        hint: Some("mp3".into()),
    };
    player.load("a", input, 0.0, &[]);
    let duration = player.until_playing(0.0).duration;
    player.send(PlaybackCommand::Seek(duration));
    let (seen, _) = player.end();
    assert!(close(seen.position, duration), "{seen:?}");
    assert_eq!(seen.error, "");
}
