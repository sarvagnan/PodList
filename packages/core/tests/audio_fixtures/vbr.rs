//! MP3s with a variable bitrate as long as real ones, and the tables that encoders put
//! before them. The demuxer's own tests use this too.

const KBPS: [usize; 14] = [
    32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
];
/// Samples and per second.
pub const FRAME: f64 = 1152.0;
pub const RATE: f64 = 44_100.0;
/// What readers make of a tag without the encoder's delay.
pub const DELAY: f64 = 529.0;

/// Silence at 44.1 kHz in mono, with its number in its last bytes.
fn frame(kbps: usize, number: u32) -> Vec<u8> {
    let bitrate = KBPS.iter().position(|&k| k == kbps).unwrap() as u8 + 1;
    let mut out = vec![0xFF, 0xFB, bitrate << 4, 0xC4];
    out.resize(144_000 * kbps / 44_100 - 4, 0);
    out.extend(number.to_be_bytes());
    out
}

/// Passages of so many seconds, each at bitrates that vary around one.
pub fn passages(parts: &[(f64, usize)]) -> Vec<u8> {
    let (mut out, mut number, mut noise) = (Vec::new(), 0, 1u32);
    for &(seconds, kbps) in parts {
        let middle = KBPS.iter().position(|&k| k == kbps).unwrap();
        let mut now = middle;
        for i in 0..(seconds * RATE / FRAME) as u32 {
            // It changes every half a second or so, as between words.
            if i % 20 == 0 {
                noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                now = (middle + (noise >> 24) as usize % 5).saturating_sub(2);
            }
            out.extend(frame(KBPS[now.min(KBPS.len() - 1)], number));
            number += 1;
        }
    }
    out
}

/// [`passages`] in ADTS, whose frames also differ from one to the next.
pub fn adts_passages(parts: &[(f64, usize)]) -> Vec<u8> {
    let (mut out, mut number, mut noise) = (Vec::new(), 0u32, 1u32);
    for &(seconds, kbps) in parts {
        let average = kbps * 125 * 1024 / 44_100;
        for _ in 0..(seconds * RATE / 1024.0) as u32 {
            noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let length = average * 3 / 4 + (noise >> 16) as usize % (average / 2);
            let start = out.len();
            // AAC-LC, 44.1 kHz, one channel.
            out.extend([0xFF, 0xF1, 0x50, 0x40 | (length >> 11) as u8]);
            out.extend([(length >> 3) as u8, (length << 5) as u8 | 0x1F, 0xFC]);
            out.resize(start + length - 4, 0);
            out.extend(number.to_be_bytes());
            number += 1;
        }
    }
    out
}

/// Frames that all have this bitrate.
pub fn constant(seconds: f64, kbps: usize, from: u32) -> Vec<u8> {
    let frames = (seconds * RATE / FRAME) as u32;
    (from..from + frames).flat_map(|n| frame(kbps, n)).collect()
}

/// How long each frame is.
fn lengths(audio: &[u8]) -> Vec<usize> {
    let (mut out, mut at) = (Vec::new(), 0);
    while at + 4 <= audio.len() {
        let kbps = KBPS[usize::from(audio[at + 2] >> 4) - 1];
        out.push(144_000 * kbps / 44_100 + usize::from(audio[at + 2] >> 1 & 1));
        at += out[out.len() - 1];
    }
    out
}

fn tag(name: &[u8; 4], at: usize, fields: &[u8]) -> Vec<u8> {
    let mut out = vec![0; 4 + at];
    out[..4].copy_from_slice(&[0xFF, 0xFB, 0x90, 0xC4]);
    out.extend(name);
    out.extend(fields);
    assert!(out.len() <= 417);
    out.resize(417, 0);
    out
}

/// `audio` after a tag with a table made like FFmpeg makes it.
pub fn with_xing(audio: &[u8]) -> Vec<u8> {
    let lengths = lengths(audio);
    let mut size = 417;
    let (mut notes, mut every, mut seen) = (Vec::new(), 1, 0);
    for length in &lengths {
        size += length;
        seen += 1;
        if seen == every {
            notes.push(size);
            seen = 0;
        }
        if notes.len() == 400 {
            notes = notes.chunks(2).map(|pair| pair[1]).collect();
            every *= 2;
        }
    }
    let mut fields = 7u32.to_be_bytes().to_vec();
    fields.extend((lengths.len() as u32).to_be_bytes());
    fields.extend((size as u32).to_be_bytes());
    fields.push(0);
    fields.extend((1..100).map(|i| (256 * notes[i * notes.len() / 100] / size) as u8));
    fields.extend(b"Lavf");
    [tag(b"Xing", 17, &fields), audio.to_vec()].concat()
}

/// `audio` after a tag with Fraunhofer's table.
pub fn with_vbri(audio: &[u8]) -> Vec<u8> {
    const SCALE: usize = 16;
    let lengths = lengths(audio);
    let step = lengths.len().div_ceil(150);
    let mut fields = [1u16, 0, 0].map(u16::to_be_bytes).concat();
    fields.extend((audio.len() as u32 + 417).to_be_bytes());
    fields.extend((lengths.len() as u32).to_be_bytes());
    let steps = lengths.chunks(step);
    for field in [steps.len(), SCALE, 2, step] {
        fields.extend((field as u16).to_be_bytes());
    }
    for step in steps {
        fields.extend(((step.iter().sum::<usize>() / SCALE) as u16).to_be_bytes());
    }
    [tag(b"VBRI", 32, &fields), audio.to_vec()].concat()
}
