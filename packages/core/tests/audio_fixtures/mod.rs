//! Compressed audio for the playback tests, whole and in the containers hosts send it in.
#![allow(dead_code)]

pub mod host;
pub mod vbr;

use podlist_core::domain::types::ResolvedAudioSettings;
use podlist_core::playback::{AudioDecoder, AudioInput, DecoderError};
use std::f64::consts::TAU;

/// Constant 64 kbps with a LAME tag.
pub const MPEG1: &[u8] = include_bytes!("../fixtures/audio/mpeg1.mp3");
/// Constant 16 kbps, so a frame can need the bits of many before it.
pub const MPEG2: &[u8] = include_bytes!("../fixtures/audio/mpeg2.mp3");
pub const VBR: &[u8] = include_bytes!("../fixtures/audio/vbr.mp3");
pub const ADTS: &[u8] = include_bytes!("../fixtures/audio/lc.aac");
pub const VORBIS: &[u8] = include_bytes!("../fixtures/audio/vorbis.ogg");

/// Three seconds of [`tones`] from FFmpeg, which has an edit list for its padding, in
/// one piece and in fragments, and from Apple's encoder, which has a note for iTunes.
pub const FFMPEG_M4A: &[u8] = include_bytes!("../fixtures/audio/ffmpeg.m4a");
pub const FRAGMENTED_M4A: &[u8] = include_bytes!("../fixtures/audio/fragments.m4a");
pub const APPLE_M4A: &[u8] = include_bytes!("../fixtures/audio/apple.m4a");

pub const AAC_RATE: u32 = 44_100;
const AAC_FRAME: u32 = 1024;

/// The source of [`FFMPEG_M4A`] and [`APPLE_M4A`], as `generate.py` makes it.
pub fn tones() -> Vec<f32> {
    let mut phase = 0.0;
    (0..3 * AAC_RATE)
        .map(|i| {
            let t = f64::from(i) / f64::from(AAC_RATE);
            let pitch = 130.0 + 45.0 * (1.7 * t).sin() + 20.0 * (7.3 * t + 1.0).sin() + 4.0 * t;
            phase += TAU * pitch / f64::from(AAC_RATE);
            let harmonics = (1..13).map(f64::from);
            let tone: f64 = harmonics.map(|n| (n * phase + n * n).sin() / n).sum();
            let level = 0.6 + 0.35 * (TAU * 3.1 * t + t.sin()).sin();
            (level * 6_000.0 * tone / 32_768.0) as f32
        })
        .collect()
}

/// An MP3 without its ID3 header and the frame that holds its encoder's tag.
pub fn untagged(mp3: &[u8]) -> &[u8] {
    let frame = |from| {
        (from..)
            .find(|&i| mp3[i] == 0xFF && mp3[i + 1] >= 0xF2)
            .unwrap()
    };
    let tag = frame(0);
    let next = frame(tag + 4);
    assert!(
        mp3[tag..next]
            .windows(4)
            .any(|w| w == b"Info" || w == b"Xing")
    );
    &mp3[next..]
}

/// `audio`, `times` after each other.
pub fn repeated(audio: &[u8], times: usize) -> Vec<u8> {
    audio.repeat(times)
}

/// The AAC packets of an ADTS file, `times` after each other.
fn packets(times: usize) -> Vec<&'static [u8]> {
    let mut packets = Vec::new();
    let mut rest = ADTS;
    while !rest.is_empty() {
        let length =
            usize::from(rest[3] & 3) << 11 | usize::from(rest[4]) << 3 | usize::from(rest[5] >> 5);
        packets.push(&rest[7..length]);
        rest = &rest[length..];
    }
    packets.repeat(times)
}

fn atom(name: &[u8; 4], parts: &[&[u8]]) -> Vec<u8> {
    let body = parts.concat();
    let mut out = (body.len() as u32 + 8).to_be_bytes().to_vec();
    out.extend_from_slice(name);
    out.extend(body);
    out
}

fn numbers(values: &[u32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_be_bytes()).collect()
}

/// Where an M4A has its `moov`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Moov {
    Front,
    Rear,
}

/// [`ADTS`] as M4A, `times` after each other. Its edit list leaves out the first packet,
/// which only has what the encoder needs to start.
pub fn m4a(moov: Moov, times: usize) -> Vec<u8> {
    const PER_CHUNK: usize = 16;
    let packets = packets(times);
    let count = packets.len() as u32;
    let length = count * AAC_FRAME;
    let type_atom = atom(b"ftyp", &[b"M4A \0\0\0\0M4A isom"]);
    let sizes: Vec<u32> = packets.iter().map(|p| p.len() as u32).collect();
    let describe = |audio_at: u32| {
        let mut at = audio_at;
        let chunks: Vec<u32> = sizes
            .chunks(PER_CHUNK)
            .map(|chunk| {
                let start = at;
                at += chunk.iter().sum::<u32>();
                start
            })
            .collect();
        let decoder = [
            &[4, 17, 0x40, 0x15][..],
            &[0; 11],
            // AAC-LC, 44.1 kHz, one channel.
            &[5, 2, 0x12, 0x08],
        ]
        .concat();
        let es = [&[3, 25, 0, 1, 0][..], &decoder, &[6, 1, 2]].concat();
        let mp4a = atom(
            b"mp4a",
            &[
                &[0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0],
                &[0, 1, 0, 16, 0, 0, 0, 0],
                &(AAC_RATE << 16).to_be_bytes(),
                &atom(b"esds", &[&[0; 4], &es]),
            ],
        );
        let table = atom(
            b"stbl",
            &[
                &atom(b"stsd", &[&numbers(&[0, 1]), &mp4a]),
                &atom(b"stts", &[&numbers(&[0, 1, count, AAC_FRAME])]),
                &atom(b"stsc", &[&numbers(&[0, 1, 1, PER_CHUNK as u32, 1])]),
                &atom(b"stsz", &[&numbers(&[0, 0, count]), &numbers(&sizes)]),
                &atom(
                    b"stco",
                    &[&numbers(&[0, chunks.len() as u32]), &numbers(&chunks)],
                ),
            ],
        );
        let data = atom(b"url ", &[&numbers(&[1])]);
        let info = atom(
            b"minf",
            &[
                &atom(b"smhd", &[&[0; 8]]),
                &atom(b"dinf", &[&atom(b"dref", &[&numbers(&[0, 1]), &data])]),
                &table,
            ],
        );
        let media = atom(
            b"mdia",
            &[
                &atom(b"mdhd", &[&numbers(&[0, 0, 0, AAC_RATE, length, 0])]),
                &atom(
                    b"hdlr",
                    &[&numbers(&[0, 0]), b"soun", &numbers(&[0, 0, 0]), &[0]],
                ),
                &info,
            ],
        );
        let movie = numbers(&[0, 0, 0, AAC_RATE, length]);
        let track = numbers(&[7, 0, 0, 1, 0, length]);
        let edits = numbers(&[0, 1, length - AAC_FRAME, AAC_FRAME, 1 << 16]);
        atom(
            b"moov",
            &[
                &atom(b"mvhd", &[&movie, &[0; 76], &numbers(&[2])]),
                &atom(
                    b"trak",
                    &[
                        &atom(b"tkhd", &[&track, &[0; 60]]),
                        &atom(b"edts", &[&atom(b"elst", &[&edits])]),
                        &media,
                    ],
                ),
            ],
        )
    };
    let audio = atom(b"mdat", &[&packets.concat()]);
    let start = type_atom.len() as u32 + 8;
    match moov {
        Moov::Front => {
            let size = describe(0).len() as u32;
            [type_atom, describe(start + size), audio].concat()
        }
        Moov::Rear => [type_atom, audio, describe(start)].concat(),
    }
}

/// 16-bit mono WAV.
pub fn wav(rate: u32, samples: &[f32]) -> Vec<u8> {
    let data = samples.len() as u32 * 2;
    let mut out = b"RIFF".to_vec();
    out.extend((36 + data).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend([1u16, 1].map(u16::to_le_bytes).concat());
    out.extend([rate, rate * 2].map(u32::to_le_bytes).concat());
    out.extend([2u16, 16].map(u16::to_le_bytes).concat());
    out.extend(b"data");
    out.extend(data.to_le_bytes());
    for &s in samples {
        out.extend(((s * 32767.0) as i16).to_le_bytes());
    }
    out
}

pub fn memory(bytes: &[u8]) -> AudioInput {
    AudioInput::Memory {
        bytes: bytes.to_vec(),
        hint: None,
    }
}

/// At the audio's own rate and speed, so that its samples come out as they are.
pub fn open(input: AudioInput, rate: u32) -> Result<AudioDecoder, DecoderError> {
    AudioDecoder::open(input, rate, 1.0, &ResolvedAudioSettings::default())
}

/// What the decoder plays from where it is: the left channel, and the source time of
/// each stretch of it as its first sample, start and end.
#[derive(Default)]
pub struct Heard {
    pub samples: Vec<f32>,
    pub spans: Vec<(f64, f64, f64)>,
}

impl Heard {
    pub fn take(&mut self, decoder: &mut AudioDecoder) -> Result<bool, DecoderError> {
        let mut out = Vec::new();
        let more = decoder.decode_next_into(&mut out)?;
        let mut at = self.samples.len() as f64;
        for span in decoder.source_spans() {
            self.spans.push((at, span.start, span.end));
            at += span.frames;
        }
        self.samples.extend(out.iter().step_by(2));
        Ok(more)
    }

    /// The source time of sample `at`.
    pub fn time(&self, at: usize) -> f64 {
        let at = at as f64;
        let next = self.spans.partition_point(|span| span.0 <= at);
        let (from, start, end) = self.spans[next - 1];
        let to = self
            .spans
            .get(next)
            .map_or(self.samples.len() as f64, |s| s.0);
        start + (end - start) * (at - from) / (to - from)
    }

    /// Everything to the end, or `limit` samples.
    pub fn of(decoder: &mut AudioDecoder, limit: usize) -> Self {
        let mut heard = Self::default();
        while heard.samples.len() < limit && heard.take(decoder).unwrap() {}
        heard
    }
}
