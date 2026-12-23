//! Host driver for scripts/audio/speed.py. Runs the production Rust speed path
//! on a local fixture and never opens an audio device. Never shipped to clients.
#![forbid(unsafe_code)]

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[cfg(not(feature = "playback"))]
fn main() -> Result<()> {
    Err("build with --features playback".into())
}

#[cfg(feature = "playback")]
fn main() -> Result<()> {
    host::run()
}

#[cfg(feature = "playback")]
mod host {
    use super::Result;
    use podlist_core::domain::types::ResolvedAudioSettings;
    use podlist_core::playback::engine::PlaybackSnapshot;
    use podlist_core::playback::{
        AudioDecoder, AudioInput, AudioTrack, PlaybackCommand, PlaybackEngine, PlaybackEvent,
        WsolaTimeScaler,
    };
    use serde_json::{Value, json};
    use std::hint::black_box;
    use std::time::{Duration, Instant};
    use std::{env, fs, thread};

    const RATE: u32 = 48_000;
    const BLOCK: usize = 1024 * 2;

    pub fn run() -> Result<()> {
        let args: Vec<String> = env::args().skip(1).collect();
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let report = match args.as_slice() {
            ["scale", input, output, speed, passes] => {
                scale(input, output, speed.parse()?, passes.parse()?)?
            }
            ["decode", input, output, speed] => decode(input, output, speed.parse()?)?,
            ["changes", input, output, start, changes @ ..] => {
                change(input, output, start.parse()?, changes)?
            }
            ["seek", input, output, speed, targets @ ..] => {
                seek(input, output, speed.parse()?, targets)?
            }
            ["transport", input, speed] => transport(input, speed.parse()?)?,
            _ => return Err("expected scale, decode, changes, seek or transport".into()),
        };
        println!("{report}");
        Ok(())
    }

    fn save(path: &str, pcm: &[f32]) -> Result<()> {
        let bytes: Vec<u8> = pcm.iter().flat_map(|v| v.to_le_bytes()).collect();
        fs::write(path, bytes)?;
        Ok(())
    }

    fn millis(from: Instant) -> f64 {
        from.elapsed().as_secs_f64() * 1000.
    }

    fn input(path: &str) -> AudioInput {
        AudioInput::LocalFile {
            path: path.into(),
            hint: Some("wav".into()),
        }
    }

    fn open(path: &str, speed: f64) -> Result<AudioDecoder> {
        let settings = ResolvedAudioSettings::default();
        Ok(AudioDecoder::open(input(path), RATE, speed, &settings)?)
    }

    /// WSOLA alone on decoded Float32. Reports the quickest pass.
    fn scale(input: &str, output: &str, speed: f64, passes: usize) -> Result<Value> {
        let raw = fs::read(input)?;
        let pcm: Vec<f32> = raw
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect();
        let mut best = f64::INFINITY;
        let mut out = Vec::new();
        for _ in 0..passes {
            let mut scaler = WsolaTimeScaler::new(RATE, speed);
            out = Vec::with_capacity(pcm.len() * 2);
            let start = Instant::now();
            // Match the decoder's end-of-file rule, including short clips.
            let (body, ending) =
                pcm.split_at(pcm.len().saturating_sub(scaler.reserve_frames() * 2));
            for block in body.chunks(BLOCK) {
                scaler.process(block, &mut out);
            }
            scaler.finish(ending, &mut out);
            black_box(&out);
            best = best.min(millis(start));
        }
        save(output, &out)?;
        Ok(json!({ "ms": best }))
    }

    /// The complete file path: Symphonia, DSP with effects off, then WSOLA.
    fn decode(path: &str, output: &str, speed: f64) -> Result<Value> {
        let start = Instant::now();
        let mut decoder = open(path, speed)?;
        let mut out = Vec::new();
        while decoder.decode_next_into(&mut out)? {}
        let ms = millis(start);
        save(output, &out)?;
        Ok(json!({ "ms": ms }))
    }

    /// Apply `seconds:speed` changes between decoder packets, as the worker does.
    fn change(path: &str, output: &str, start: f64, changes: &[&str]) -> Result<Value> {
        let mut decoder = open(path, start)?;
        let mut out = Vec::new();
        let mut marks = Vec::new();
        for item in changes {
            let (at, speed) = item.split_once(':').ok_or("expected seconds:speed")?;
            let (at, speed): (f64, f64) = (at.parse()?, speed.parse()?);
            while decoder.position_seconds() < at && decoder.decode_next_into(&mut out)? {}
            decoder.set_speed(speed);
            marks.push(json!({ "frame": out.len() / 2, "speed": speed }));
        }
        while decoder.decode_next_into(&mut out)? {}
        save(output, &out)?;
        Ok(json!({ "changes": marks }))
    }

    /// Warm local seeks. Each one keeps at least a second of output.
    fn seek(path: &str, output: &str, speed: f64, targets: &[&str]) -> Result<Value> {
        let mut decoder = open(path, speed)?;
        let mut out = Vec::new();
        while out.len() < RATE as usize * 2 && decoder.decode_next_into(&mut out)? {}
        let mut marks = Vec::new();
        for target in targets {
            let target: f64 = target.parse()?;
            let frame = out.len() / 2;
            let start = Instant::now();
            let position = decoder.seek(target)?;
            decoder.decode_next_into(&mut out)?;
            let ms = millis(start);
            let end = (frame + RATE as usize) * 2;
            while out.len() < end && decoder.decode_next_into(&mut out)? {}
            marks.push(json!({
                "frame": frame, "target": target, "position": position, "ms": ms,
            }));
        }
        save(output, &out)?;
        Ok(json!({ "seeks": marks }))
    }

    struct Session {
        engine: PlaybackEngine,
        events: async_channel::Receiver<PlaybackEvent>,
    }

    impl Session {
        fn start(path: &str, speed: f64) -> Result<(Self, Instant)> {
            // Muted means no device: the worker drains on its virtual clock.
            let (engine, events) = PlaybackEngine::spawn_headless(true);
            engine.send(PlaybackCommand::Load(Box::new(AudioTrack {
                episode_id: "speed".into(),
                playlist_id: String::new(),
                title: String::new(),
                podcast: String::new(),
                artwork_url: String::new(),
                input: input(path),
                start_position: 0.,
                duration_hint: None,
                speed,
                skip_outro: 0.,
                audio_settings: ResolvedAudioSettings::default(),
                chapters: vec![],
                autoplay: true,
            })));
            let session = Self { engine, events };
            session.until(|s| s.playing)?;
            Ok((session, Instant::now()))
        }

        fn next(&self, deadline: Instant) -> Result<PlaybackEvent> {
            loop {
                match self.events.try_recv() {
                    Ok(event) => return Ok(event),
                    Err(async_channel::TryRecvError::Closed) => {
                        return Err("the playback worker stopped".into());
                    }
                    Err(_) if Instant::now() > deadline => {
                        return Err("the playback worker timed out".into());
                    }
                    Err(_) => thread::sleep(Duration::from_micros(200)),
                }
            }
        }

        fn until(&self, ready: impl Fn(&PlaybackSnapshot) -> bool) -> Result<PlaybackSnapshot> {
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                if let PlaybackEvent::Snapshot(s) = self.next(deadline)?
                    && ready(&s)
                {
                    return Ok(s);
                }
            }
        }
    }

    /// Where `position - speed * time` settles, in seconds.
    fn intercept(points: &[(f64, f64)], speed: f64) -> Result<f64> {
        let mut values: Vec<f64> = points.iter().map(|(t, p)| p - t * speed).collect();
        values.sort_by(f64::total_cmp);
        let middle = values.get(values.len() / 2).copied();
        middle.ok_or_else(|| "no position reports".into())
    }

    /// The production worker on its virtual clock. It discards the samples, so
    /// this times commands, the Position clock and the end event only.
    fn transport(path: &str, speed: f64) -> Result<Value> {
        let (session, start) = Session::start(path, speed)?;
        let deadline = start + Duration::from_secs(60);
        while !matches!(session.next(deadline)?, PlaybackEvent::TrackEnded { .. }) {}
        let ended_ms = millis(start);
        session.engine.send(PlaybackCommand::Shutdown);

        let (session, start) = Session::start(path, speed)?;
        let watch = |seconds: f64| -> Result<Vec<(f64, f64)>> {
            let from = start.elapsed().as_secs_f64();
            let mut points = Vec::new();
            while start.elapsed().as_secs_f64() < from + seconds {
                let snapshot = session.until(|s| s.playing)?;
                points.push((start.elapsed().as_secs_f64(), snapshot.position));
            }
            Ok(points)
        };
        let before = watch(1.2)?;
        let next = if speed < 2. { speed + 1. } else { speed - 1. };
        let sent = Instant::now();
        let at = start.elapsed().as_secs_f64();
        session.engine.send(PlaybackCommand::SetSpeed(next));
        session.until(|s| s.speed == next)?;
        let change_ack_ms = millis(sent);
        // Audio already queued keeps the old speed. The Position clock bends
        // when the new speed starts to play.
        watch(0.8)?;
        let after = watch(0.8)?;
        let bend = (intercept(&before, speed)? - intercept(&after, next)?) / (next - speed);
        let sent = Instant::now();
        session.engine.send(PlaybackCommand::Seek(1.));
        session.until(|s| s.position < 1.2)?;
        let seek_ack_ms = millis(sent);
        session.engine.send(PlaybackCommand::Shutdown);
        Ok(json!({
            "ended_ms": ended_ms, "change_ack_ms": change_ack_ms,
            "change_heard_ms": (bend - at) * 1000., "seek_ack_ms": seek_ack_ms,
        }))
    }
}
