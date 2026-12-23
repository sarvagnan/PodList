//! Normalize Volume from background scans of downloads: the maps on disk, what the
//! decoder makes of them, and the session's download actions. Synthetic audio and
//! hosts on this machine only.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
use podlist_core::domain::types::{ResolvedAudioSettings, TrimSilence};
use podlist_core::playback::{AudioDecoder, AudioInput, DownloadGains};
use std::f64::consts::TAU;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

const RATE: u32 = 8_000;

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("podlist-gains-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    /// As `DownloadFiles` writes: a new file renamed over the old one.
    fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let (part, audio) = (self.path(&format!("{name}.part")), self.audio(name));
        fs::write(&part, bytes).unwrap();
        fs::rename(part, &audio).unwrap();
        audio
    }

    fn path(&self, file: &str) -> PathBuf {
        self.0.join(file)
    }

    fn audio(&self, name: &str) -> PathBuf {
        self.path(&format!("{name}.audio"))
    }

    fn files(&self) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(&self.0)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn map(audio: &Path) -> PathBuf {
    PathBuf::from(format!("{}.gain", audio.display()))
}

/// A 440 Hz tone in 16-bit mono, at `levels` for `each` seconds.
fn wav(levels: &[f64], each: f64) -> Vec<u8> {
    let frames = (each * RATE as f64) as usize;
    let samples: Vec<i16> = levels
        .iter()
        .flat_map(|level| std::iter::repeat_n(level, frames))
        .enumerate()
        .map(|(i, level)| ((TAU * 440.0 * i as f64 / RATE as f64).sin() * level * 32767.0) as i16)
        .collect();
    let data = samples.len() as u32 * 2;
    let mut out = b"RIFF".to_vec();
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    for word in [16, 1 | 1 << 16, RATE, RATE * 2, 2 | 16 << 16] {
        out.extend_from_slice(&word.to_le_bytes());
    }
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    out.extend(samples.iter().flat_map(|s| s.to_le_bytes()));
    out
}

fn until(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(120);
    while !done() {
        assert!(Instant::now() < deadline, "waiting for {what}");
        thread::sleep(Duration::from_millis(5));
    }
}

fn settings(normalize_volume: bool) -> ResolvedAudioSettings {
    ResolvedAudioSettings {
        normalize_volume,
        ..Default::default()
    }
}

fn local(audio: &Path) -> AudioInput {
    AudioInput::LocalFile {
        path: audio.to_owned(),
        hint: Some("wav".into()),
    }
}

fn open(audio: &Path, settings: &ResolvedAudioSettings) -> AudioDecoder {
    AudioDecoder::open(local(audio), RATE, 1.0, settings).unwrap()
}

/// Decode `seconds` of output, or to the end.
fn decode(decoder: &mut AudioDecoder, seconds: f64) -> Vec<f32> {
    let mut out = Vec::new();
    let frames = (seconds * RATE as f64) as usize;
    while out.len() < frames * 2 && decoder.decode_next_into(&mut out).unwrap() {}
    out
}

/// RMS level in dB of the left channel between two times of `pcm`.
fn level(pcm: &[f32], from: f64, to: f64) -> f64 {
    let frame = |t: f64| (t * RATE as f64) as usize * 2;
    let part = pcm[frame(from)..frame(to)].as_chunks::<2>().0;
    let power = part.iter().map(|f| f64::from(f[0]).powi(2)).sum::<f64>() / part.len() as f64;
    10.0 * power.log10()
}

const QUIET_LOUD: [f64; 3] = [0.03, 0.4, 0.03];

/// A scanned file with a quiet, a loud and a quiet passage of 6 seconds each.
fn scanned(folder: &Folder) -> PathBuf {
    let audio = folder.write("a", &wav(&QUIET_LOUD, 6.0));
    let gains = DownloadGains::open(&folder.0);
    until("the map", || map(&audio).exists());
    drop(gains);
    audio
}

#[test]
fn a_seek_plays_a_passage_as_loud_as_playing_up_to_it() {
    let folder = Folder::new();
    let audio = scanned(&folder);
    let on = settings(true);
    let whole = decode(&mut open(&audio, &on), 60.0);
    assert_eq!(whole.len(), 18 * RATE as usize * 2);
    for target in [0.0, 3.0, 5.5, 6.2, 9.0, 12.05, 16.0] {
        let mut decoder = open(&audio, &on);
        let at = decoder.seek(target).unwrap();
        let after = decode(&mut decoder, 0.5);
        let difference = level(&after, 0.0, 0.4) - level(&whole, at, at + 0.4);
        assert!(difference.abs() < 0.1, "{difference} dB at {target}");
    }

    // The estimate made while playing has to find the level again, so this is the map.
    fs::remove_file(map(&audio)).unwrap();
    let mut decoder = open(&audio, &on);
    decoder.seek(3.0).unwrap();
    let estimated = decode(&mut decoder, 0.5);
    assert!((level(&estimated, 0.0, 0.1) - level(&whole, 3.0, 3.1)).abs() > 3.0);
}

#[test]
fn trimmed_playback_keeps_gains_on_their_source_time() {
    let folder = Folder::new();
    let audio = folder.write("a", &wav(&[0.03, 0.0, 0.4, 0.0, 0.03], 4.0));
    let gains = DownloadGains::open(&folder.0);
    until("the map", || map(&audio).exists());
    drop(gains);

    let whole = decode(&mut open(&audio, &settings(true)), 60.0);
    let mut decoder = open(
        &audio,
        &ResolvedAudioSettings {
            trim_silence: TrimSilence::Aggressive,
            ..settings(true)
        },
    );
    let (mut out, mut spans) = (Vec::new(), Vec::new());
    while decoder.decode_next_into(&mut out).unwrap() {
        spans.extend_from_slice(decoder.source_spans());
    }
    let removed = (whole.len() - out.len()) as f64 / 2.0 / RATE as f64;
    assert!(removed > 3.0, "removed only {removed} s");
    assert!((spans.last().unwrap().end - 20.0).abs() < 1e-6);
    // Where each passage's middle ended up in the shorter output.
    for source in [2.0, 10.0, 18.0] {
        let before = spans.iter().take_while(|s| s.end <= source);
        let at = before.map(|s| s.frames).sum::<f64>() / RATE as f64;
        let difference = level(&out, at, at + 1.0) - level(&whole, source, source + 1.0);
        assert!(difference.abs() < 0.1, "{difference} dB at {source}");
    }
}

#[test]
fn the_setting_alone_decides_whether_a_map_is_heard() {
    let folder = Folder::new();
    let audio = scanned(&folder);
    let plain = folder.path("plain.wav");
    fs::copy(&audio, &plain).unwrap();
    let stored = fs::read(map(&audio)).unwrap();

    let off = decode(&mut open(&audio, &settings(false)), 60.0);
    assert_eq!(off, decode(&mut open(&plain, &settings(false)), 60.0));

    // On during playback: no jump, then the planned volume. Off again: the original.
    let whole = decode(&mut open(&audio, &settings(true)), 60.0);
    let mut decoder = open(&audio, &settings(false));
    let mut out = decode(&mut decoder, 2.0);
    let turned_on = out.len() / 2;
    decoder.set_audio_settings(&settings(true));
    out.extend(decode(&mut decoder, 2.0));
    let turned_off = out.len() as f64 / 2.0 / RATE as f64;
    decoder.set_audio_settings(&settings(false));
    out.extend(decode(&mut decoder, 60.0));
    assert_eq!(out.len(), whole.len());
    let step = |pcm: &[f32], frame: usize| (pcm[frame * 2] - pcm[frame * 2 - 2]).abs();
    let largest = (1..4_000).map(|f| step(&off, f)).fold(0.0, f32::max);
    assert!(step(&out, turned_on) <= largest * 1.1);
    let at = turned_on as f64 / RATE as f64 + 0.1;
    assert!((level(&out, at, at + 1.0) - level(&whole, at, at + 1.0)).abs() < 0.1);
    let at = turned_off + 1.5;
    assert!((level(&out, at, at + 0.4) - level(&off, at, at + 0.4)).abs() < 0.2);
    assert_eq!(fs::read(map(&audio)).unwrap(), stored);
}

#[test]
fn a_relaunch_uses_the_stored_map_and_rebuilds_a_damaged_one() {
    let folder = Folder::new();
    let audio = scanned(&folder);
    let path = map(&audio);
    let stored = fs::read(&path).unwrap();
    // Ten gains per second and nothing else that grows.
    assert!(stored.len() <= 180 * 4 + 64);
    let written = fs::metadata(&path).unwrap().modified().unwrap();

    // Files are done in turn, so "b" finishing means "a" was looked at.
    fs::write(folder.audio("gone").with_extension("audio.gain"), b"x").unwrap();
    fs::write(folder.path("a.audio.gain.part"), b"x").unwrap();
    let gains = DownloadGains::open(&folder.0);
    until("the sweep", || {
        folder.files() == ["a.audio", "a.audio.gain"]
    });
    let b = folder.write("b", &wav(&[0.1], 1.0));
    gains.completed(b.clone());
    until("the second map", || map(&b).exists());
    drop(gains);
    assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), written);

    fs::write(&path, &stored[..stored.len() / 2]).unwrap();
    let _gains = DownloadGains::open(&folder.0);
    until("the repair", || fs::read(&path).is_ok_and(|b| b == stored));
}

#[test]
fn closing_the_library_ends_a_scan_that_the_next_opening_finishes() {
    let folder = Folder::new();
    let long = folder.write("long", &wav(&[0.1], 1_200.0));
    let gains = DownloadGains::open(&folder.0);
    thread::sleep(Duration::from_millis(60));
    drop(gains);
    thread::sleep(Duration::from_millis(500));
    assert_eq!(folder.files(), ["long.audio"]);

    let _gains = DownloadGains::open(&folder.0);
    until("the whole map", || map(&long).exists());
    assert!(fs::metadata(map(&long)).unwrap().len() > 12_000 * 4);
    assert_eq!(folder.files(), ["long.audio", "long.audio.gain"]);
}

#[test]
fn playback_goes_on_during_a_scan_and_takes_the_map_when_it_is_done() {
    let folder = Folder::new();
    let audio = folder.write("a", &wav(&[0.03, 0.4, 0.03], 100.0));
    let on = settings(true);
    let mut decoder = open(&audio, &on);
    let mut out = decode(&mut decoder, 1.0);
    let gains = DownloadGains::open(&folder.0);
    // A map never makes the decoder wait: this is far less than a scan's rest alone.
    while !map(&audio).exists() && out.len() < 90 * RATE as usize * 2 {
        let began = Instant::now();
        out.extend(decode(&mut decoder, 0.1));
        assert!(began.elapsed() < Duration::from_secs(1));
        thread::sleep(Duration::from_millis(20));
    }
    until("the map", || map(&audio).exists());
    // Published right after it is stored. The scan thread takes the next file then.
    let next = folder.write("b", &wav(&[0.1], 1.0));
    gains.completed(next.clone());
    until("the next map", || map(&next).exists());

    let at = decoder.seek(150.0).unwrap();
    let after = decode(&mut decoder, 0.5);
    let mut fresh = open(&audio, &on);
    assert_eq!(fresh.seek(150.0).unwrap(), at);
    assert_eq!(after, decode(&mut fresh, 0.5));
}

#[test]
fn a_replaced_download_gets_its_own_map_and_the_old_player_keeps_none() {
    let folder = Folder::new();
    let audio = scanned(&folder);
    let old = fs::read(map(&audio)).unwrap();
    // The same length, so only the file itself tells them apart.
    let next = wav(&[0.4, 0.03, 0.4], 6.0);
    assert_eq!(next.len() as u64, fs::metadata(&audio).unwrap().len());
    folder.write("a", &next);

    // The stale map is ignored even before the new scan.
    let plain = folder.path("plain.wav");
    fs::copy(&audio, &plain).unwrap();
    let on = settings(true);
    let mut waiting = open(&audio, &on);
    assert_eq!(
        decode(&mut waiting, 1.0),
        decode(&mut open(&plain, &on), 1.0)
    );

    let gains = DownloadGains::open(&folder.0);
    gains.completed(audio.clone());
    until("the new map", || {
        fs::read(map(&audio)).is_ok_and(|b| b != old)
    });
    let whole = decode(&mut open(&audio, &on), 60.0);
    // Both loud ends are turned down and the quiet middle is turned up.
    let applied =
        |t: f64, source: f64| level(&whole, t, t + 1.0) - 20.0 * (source / 2f64.sqrt()).log10();
    assert!(applied(3.0, 0.4) < -2.0 && applied(9.0, 0.03) > 6.0);

    fs::remove_file(&audio).unwrap();
    gains.removed(&audio);
    drop(gains);
    assert_eq!(folder.files(), ["plain.wav"]);
}

#[test]
fn audio_without_a_possible_map_plays_and_is_tried_once() {
    let folder = Folder::new();
    let bad = folder.write("bad", &[7; 4_096]);
    let gains = DownloadGains::open(&folder.0);
    until("the answer", || map(&bad).exists());
    drop(gains);
    let written = fs::metadata(map(&bad)).unwrap().modified().unwrap();

    let good = folder.write("good", &wav(&[0.1], 1.0));
    let gains = DownloadGains::open(&folder.0);
    until("the other file", || map(&good).exists());
    drop(gains);
    let again = fs::metadata(map(&bad)).unwrap().modified().unwrap();
    assert_eq!(again, written);
}

mod session {
    use super::*;
    use podlist_core::domain::types::{Episode, PlaybackSettings, State, Subscription};
    use podlist_core::session::{
        Command, OpenedRustSession, RustSession, SessionBackend, SessionConfig,
    };
    use podlist_core::storage::{DownloadFiles, LocalDatabase};
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    /// Answers every request with the same audio. Returns its address.
    fn host(body: Vec<u8>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut lines = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                while lines.read_line(&mut line).unwrap_or(0) > 2 {
                    line.clear();
                }
                let length = body.len();
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n"
                );
                let _ = stream.write_all(&body);
            }
        });
        base
    }

    fn library(dir: &Path, base: &str) -> DownloadFiles {
        let library = dir.join("standalone");
        fs::create_dir_all(&library).unwrap();
        let mut db = LocalDatabase::open(library.join("library.sqlite")).unwrap();
        db.upsert_subscriptions(&[Subscription {
            id: "pod".into(),
            feed_url: format!("{base}/feed"),
            website_url: None,
            title: "Test Podcast".into(),
            author: None,
            description: None,
            artwork: None,
            subscribed_at: 0,
            unsubscribed_at: None,
            played_threshold: None,
            playback_settings: Default::default(),
        }])
        .unwrap();
        db.upsert_episodes(&["old", "new"].map(|id| Episode {
            id: id.into(),
            subscription_id: "pod".into(),
            guid: id.into(),
            title: id.into(),
            description: String::new(),
            published: 0,
            duration: None,
            audio_url: format!("{base}/{id}.wav"),
            website_url: None,
            artwork: None,
            chapters: Vec::new(),
            audio_updated_at: None,
        }))
        .unwrap();
        db.save_state(&State::initial(PlaybackSettings::default()))
            .unwrap();
        DownloadFiles::new(library.join("downloads")).unwrap()
    }

    fn send(session: &OpenedRustSession, action: &str, id: &str) {
        session.backend.send(Command::new(action, id, "", 0.0));
    }

    #[test]
    fn download_actions_make_replace_and_delete_maps_in_the_open_library_only() {
        let folder = Folder::new();
        let files = library(&folder.0, &host(wav(&[0.1], 2.0)));
        let (old, new) = (files.path_for("old"), files.path_for("new"));
        files.write("old", &wav(&[0.3], 2.0)).unwrap();
        let other = folder.path("server-0123456789abcdef/downloads");
        fs::create_dir_all(&other).unwrap();
        let foreign = other.join("x.audio");
        fs::write(&foreign, wav(&[0.3], 1.0)).unwrap();

        let session = RustSession::open_with_config(SessionConfig {
            data_dir: Some(folder.0.clone()),
            muted: true,
            mcp_enabled: Some(false),
            cli_enabled: Some(false),
            use_memory_secrets: true,
        });
        send(&session, "start", "");
        send(&session, "standalone", "");
        until("the stored download's map", || map(&old).exists());
        let first = fs::read(map(&old)).unwrap();

        send(&session, "download", "new");
        until("the new download's map", || map(&new).exists());
        send(&session, "download", "old");
        until("the replacement's map", || {
            fs::read(map(&old)).is_ok_and(|bytes| bytes != first)
        });

        send(&session, "removeDownload", "new");
        until("the removal", || !new.exists() && !map(&new).exists());
        assert!(map(&old).exists() && !map(&foreign).exists());
        send(&session, "quit", "");
        session.closed.recv_blocking().unwrap();
    }
}
