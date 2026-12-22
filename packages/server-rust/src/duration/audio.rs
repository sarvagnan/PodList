//! Inspect small windows of audio. No decoding or allocation based on media sizes.
use super::Window;

fn u32_at(data: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_be_bytes(
        data.get(offset..)?.get(..4)?.try_into().ok()?,
    ))
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Frame {
    rate: u32,
    kbps: u32,
    samples: u32,
    side_info: usize,
}

impl Frame {
    // MPEG Layer III. Versions 2 and 2.5 use half the samples per frame.
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        let [sync, flags, format, mode] = *bytes.first_chunk::<4>()?;
        if sync != 0xff || flags & 0xe6 != 0xe2 {
            return None;
        }
        let divisor = match (flags >> 3) & 3 {
            3 => 1,
            2 => 2,
            0 => 4,
            _ => return None,
        };
        let mono = mode >> 6 == 3;
        let (rates, samples, side_info) = if divisor == 1 {
            (
                [
                    32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
                ],
                1152,
                if mono { 17 } else { 32 },
            )
        } else {
            (
                [8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160],
                576,
                if mono { 9 } else { 17 },
            )
        };
        let kbps = *rates.get((format >> 4).checked_sub(1)? as usize)?;
        let rate = [44100, 48000, 32000].get(((format >> 2) & 3) as usize)? / divisor;
        Some(Self {
            rate,
            kbps,
            samples,
            side_info,
        })
    }

    pub fn frame_seconds(self, data: &[u8]) -> Option<f64> {
        let x = 4 + self.side_info;
        let count = match data.get(x..x + 4)? {
            b"Xing" | b"Info" if u32_at(data, x + 4)? & 1 != 0 => u32_at(data, x + 8)?,
            _ if data.get(36..40)? == b"VBRI" => u32_at(data, 50)?,
            _ => return None,
        };
        (count > 0).then_some(count as f64 * self.samples as f64 / self.rate as f64)
    }

    // Without a frame count, only estimate for matching runs at BOTH ends.
    // The padding bit may change on every frame, even on CBR files.
    fn run(self, mut bytes: &[u8], exact_end: bool) -> bool {
        let mut frames = 0;
        while bytes.len() >= 4 {
            if Self::parse(bytes) != Some(self) {
                return false;
            }
            let length =
                self.samples * 125 * self.kbps / self.rate + u32::from((bytes[2] >> 1) & 1);
            let Some(rest) = bytes.get(length as usize..) else {
                break;
            };
            frames += 1;
            bytes = rest;
        }
        frames >= 4 && (!exact_end || bytes.is_empty())
    }

    pub fn constant(self, bytes: &[u8]) -> bool {
        !matches!(
            bytes.get(4 + self.side_info..8 + self.side_info),
            Some(b"Xing" | b"Info")
        ) && bytes.get(36..40) != Some(b"VBRI")
            && self.run(bytes, false)
    }

    pub fn estimate(self, first: u64, last: &Window) -> Option<f64> {
        let mut tail = &last.bytes[..];
        let mut end = last.total;
        if tail.len() >= 128 && tail[tail.len() - 128..].starts_with(b"TAG") {
            tail = &tail[..tail.len() - 128];
            end -= 128;
        }
        // A suffix range can start in the middle of a frame.
        let matched =
            (0..tail.len().min(1441)).any(|p| tail[p] == 0xff && self.run(&tail[p..], true));
        matched.then(|| end.saturating_sub(first) as f64 / (125 * self.kbps) as f64)
    }
}

// ISO base media (M4A): skip the media payload by size, even for a trailing moov.
pub(super) enum Movie {
    Next(u64),
    Seconds(f64),
}

pub(super) fn movie(window: &Window) -> Option<Movie> {
    let mut offset = 0;
    let mut limit = window.total.checked_sub(window.start)?;
    let mut in_moov = false;
    loop {
        let Some(data) = window
            .bytes
            .get(usize::try_from(offset).ok()?..)
            .filter(|b| b.len() >= 16)
        else {
            return (offset > 0 && offset < limit && !in_moov)
                .then(|| Movie::Next(window.start + offset));
        };
        let (size, header) = match u32_at(data, 0)? {
            0 => (limit - offset, 8),
            1 => (u64::from_be_bytes(data[8..16].try_into().ok()?), 16),
            n => (n as u64, 8),
        };
        if size < header || size > limit - offset {
            return None;
        }
        match &data[4..8] {
            b"moov" if !in_moov => {
                in_moov = true;
                limit = offset + size;
                offset += header;
            }
            b"mvhd" if in_moov => {
                let body = &data[header as usize..data.len().min(usize::try_from(size).ok()?)];
                let (scale, ticks) = match body.first()? {
                    0 => (u32_at(body, 12)?, u32_at(body, 16)? as u64),
                    1 => (
                        u32_at(body, 20)?,
                        u64::from_be_bytes(body.get(24..32)?.try_into().ok()?),
                    ),
                    _ => return None,
                };
                return (scale > 0).then_some(Movie::Seconds(ticks as f64 / scale as f64));
            }
            _ => offset += size,
        }
    }
}
