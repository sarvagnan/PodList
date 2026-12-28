//! Host driver for the streaming renderer. Reads and writes interleaved stereo
//! Float32 files and never opens an audio device. Never shipped to clients.
//!
//! stream INPUT OUTPUT RATE SPEED TRIM [SOURCE_FRAME:SPEED ...]
//!
//! Prints one "frames start end" line per piece.
#![forbid(unsafe_code)]

use podlist_audio::Renderer;
use std::{env, error::Error, fs};

const BLOCK: usize = 1024;

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    let [input, output, rate, speed, trim, changes @ ..] = args.as_slice() else {
        return Err("expected input, output, rate, speed, trim and any changes".into());
    };
    let changes = changes
        .iter()
        .map(|item| {
            let (at, speed) = item.split_once(':').ok_or("expected frame:speed")?;
            Ok((at.parse()?, speed.parse()?))
        })
        .collect::<Result<Vec<(usize, f64)>, Box<dyn Error>>>()?;
    let bytes = fs::read(input)?;
    let words = bytes.as_chunks::<4>().0;
    let pcm: Vec<f32> = words.iter().map(|b| f32::from_le_bytes(*b)).collect();

    let mut renderer = Renderer::new(rate.parse()?, 2).ok_or("unsupported rate")?;
    renderer.set_experimental_hybrid(
        env::var_os("PODLIST_EXPERIMENTAL_HYBRID_SPEECH").is_some_and(|value| value == "1"),
    );
    renderer.set_speed(speed.parse()?);
    renderer.set_trim(trim.parse()?);
    let mut out = Vec::new();
    let mut buffer = vec![0f32; BLOCK * 2];
    let mut read = |renderer: &mut Renderer| {
        while let Some(piece) = renderer.read(&mut buffer) {
            let samples = buffer.iter().take(piece.frames * 2);
            out.extend(samples.flat_map(|v| v.to_le_bytes()));
            println!("{} {} {}", piece.frames, piece.start, piece.end);
        }
    };
    let (mut at, mut changes) = (0, changes.iter().peekable());
    while at < pcm.len() / 2 {
        while let Some((_, speed)) = changes.next_if(|(when, _)| *when <= at) {
            renderer.set_speed(*speed);
        }
        let stop = changes.peek().map_or(usize::MAX, |(when, _)| *when);
        let end = (at + BLOCK).min(stop).min(pcm.len() / 2);
        at += renderer.write(pcm.get(at * 2..end * 2).unwrap_or_default());
        read(&mut renderer);
    }
    renderer.finish();
    read(&mut renderer);
    fs::write(output, out)?;
    Ok(())
}
