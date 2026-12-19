//! Disposable host driver for scripts/audio/buffered.py. Never shipped to clients.
#![forbid(unsafe_code)]
use podlist_audio::buffered::{Analyzer, Plan, Record, Renderer, BLOCK, RATE, RECORD_BYTES, TICK};
use std::{
    env, fs,
    io::{self, Read, Write},
    path::Path,
    sync::mpsc,
    thread,
    time::Instant,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn save(path: &str, pcm: &[[f32; 2]]) -> Result<()> {
    let mut file = io::BufWriter::new(fs::File::create(path)?);
    for v in pcm.as_flattened() {
        file.write_all(&v.to_le_bytes())?;
    }
    file.flush()?;
    Ok(())
}

fn read_pcm(mut input: impl Read) -> Result<Vec<[f32; 2]>> {
    let mut raw = Vec::new();
    input.read_to_end(&mut raw)?;
    if raw.is_empty() || !raw.len().is_multiple_of(8) {
        return Err("expected stereo f32le".into());
    }
    let pcm: Vec<_> = raw
        .as_chunks::<8>()
        .0
        .iter()
        .map(|&[a, b, c, d, e, f, g, h]| {
            [
                f32::from_le_bytes([a, b, c, d]),
                f32::from_le_bytes([e, f, g, h]),
            ]
        })
        .collect();
    if !pcm.as_flattened().iter().all(|v| v.is_finite()) {
        return Err("invalid sample".into());
    }
    Ok(pcm)
}

// Simulate a transport with 1.6 s of decoded lead and one that starts immediately.
// Only the worker sees future PCM. A bounded queue publishes completed buckets.
fn progressive(pcm: &[[f32; 2]]) -> Result<()> {
    let mut stream = pcm.to_vec();
    let mut player = Renderer::new(true);
    let mut immediate = pcm.to_vec();
    let mut cold = Renderer::new(false);
    let mut map = Plan::default();
    let mut played = 0;
    let mut started = 0;
    thread::scope(|scope| {
        let (tx, rx) = mpsc::sync_channel(4);
        scope.spawn(move || {
            let mut analyzer = Analyzer::default();
            let mut emit = |r| {
                let _ = tx.send(r);
            };
            for packet in pcm.chunks(983) {
                analyzer.push(packet, &mut emit);
            }
            if let Some(r) = analyzer.finish() {
                emit(r);
            }
        });
        for r in rx {
            map.append(r);
            // Two seconds of additional data arrive in a burst after the first second.
            if (map.records.len() <= 10 || map.records.len() > 30) && started < immediate.len() {
                let end = (started + BLOCK).min(immediate.len());
                if let Some(chunk) = immediate.get_mut(started..end) {
                    cold.render(&map, started, chunk);
                }
                started = end;
            }
            if map.ready(played) && played < stream.len() {
                let end = (played + BLOCK).min(stream.len());
                if let Some(chunk) = stream.get_mut(played..end) {
                    player.render(&map, played, chunk);
                }
                played = end;
            }
        }
    });
    map.finish();
    player.render(&map, played, stream.get_mut(played..).ok_or("stream tail")?);
    cold.render(
        &map,
        started,
        immediate.get_mut(started..).ok_or("cold tail")?,
    );
    save("stream.f32", &stream)?;
    save("startup.f32", &immediate)?;
    let mut bytes = Vec::new();
    for r in &map.records {
        r.encode(&mut bytes);
    }
    fs::write("analysis.bin", &bytes)?;
    let start = Instant::now();
    let mut worker = Analyzer::default();
    let mut other = Plan::default();
    worker.push(pcm, |r| other.append(r));
    if let Some(last) = worker.finish() {
        other.append(last);
    }
    other.finish();
    let micros = start.elapsed().as_micros();
    if map.records != other.records || player.misses != 0 {
        return Err("packet-dependent analysis or unexpected underrun".into());
    }
    println!(
        "analysis_us={micros} bytes={} immediate_misses={}",
        bytes.len(),
        cold.misses
    );
    Ok(())
}

fn replay(pcm: &[[f32; 2]], seeks: impl Iterator<Item = String>) -> Result<()> {
    let bytes = fs::read(Path::new("analysis.bin"))?;
    if bytes.len() != pcm.len().div_ceil(BLOCK) * RECORD_BYTES {
        return Err("wrong map length".into());
    }
    let mut plan = Plan::default();
    for row in bytes.as_chunks::<RECORD_BYTES>().0 {
        plan.append(Record::decode(row).ok_or("bad map record")?);
    }
    plan.finish();
    let mut full = pcm.to_vec();
    let timer = Instant::now();
    Renderer::new(true).render(&plan, 0, &mut full);
    let micros = timer.elapsed().as_micros();
    save("reopened.f32", &full)?;
    let mut trimmed = Vec::with_capacity(full.len());
    let drops = plan.skips(2);
    let mut iter = drops.iter().copied().peekable();
    for (i, chunk) in full.chunks(TICK).enumerate() {
        if iter.next_if_eq(&(i * TICK)).is_none() {
            trimmed.extend_from_slice(chunk);
        }
    }
    save("trimmed.f32", &trimmed)?;
    for seek in seeks {
        let frame = seek.parse::<usize>()?;
        let mut out = pcm
            .get(frame..frame + RATE / 2)
            .ok_or("seek outside clip")?
            .to_vec();
        Renderer::new(plan.ready(frame)).render(&plan, frame, &mut out);
        save(&format!("seek-{frame}.f32"), &out)?;
    }
    let pos = pcm.len() as f64 / RATE as f64;
    println!(
        "render_us={micros} gentle_ms={} balanced_ms={} aggressive_ms={} onsets={} resume={:.3}",
        plan.skips(1).len() * 10,
        drops.len() * 10,
        plan.skips(3).len() * 10,
        plan.boundaries().len(),
        plan.resume(65., pos, 0.).unwrap_or(-1.)
    );
    Ok(())
}

fn main() -> Result<()> {
    let mut args = env::args().skip(1);
    let mode = args.next();
    if mode.as_deref() == Some("energy") {
        return energy(&read_pcm(fs::File::open("clips.f32")?)?);
    }
    let pcm = read_pcm(io::stdin())?;
    match mode.as_deref() {
        // Report readiness without treating the rest of the episode as EOF.
        Some("prefix") => {
            let mut analyzer = Analyzer::default();
            let mut plan = Plan::default();
            analyzer.push(&pcm, |record| plan.append(record));
            if !plan.ready(0) {
                return Err("insufficient decoded lead".into());
            }
            println!("{}", plan.records.len());
            Ok(())
        }
        Some("analyze") => progressive(&pcm),
        Some("replay") => replay(&pcm, args),
        _ => Err("expected analyze or replay".into()),
    }
}

// Wait between batches so the parent can read the kernel counters outside
// the timed path. No process launches, file reads or decoding in the interval.
fn energy(pcm: &[[f32; 2]]) -> Result<()> {
    let build = || {
        let mut plan = Plan::default();
        let mut a = Analyzer::default();
        for packet in pcm.chunks(983) {
            a.push(packet, |r| plan.append(r));
        }
        if let Some(last) = a.finish() {
            plan.append(last);
        }
        plan.finish();
        plan
    };
    let saved = build();
    let mut out = pcm.to_vec();
    println!("ready");
    for line in io::stdin().lines() {
        let mode = line?;
        for _ in 0..4 {
            out.copy_from_slice(pcm);
            match mode.as_str() {
                "online" => podlist_audio::buffered::render_online(&mut out),
                "cached" => Renderer::new(true).render(&saved, 0, &mut out),
                "first" => Renderer::new(true).render(&build(), 0, &mut out),
                _ => return Err("unknown energy mode".into()),
            }
            std::hint::black_box(&out);
        }
        println!("done");
    }
    Ok(())
}
