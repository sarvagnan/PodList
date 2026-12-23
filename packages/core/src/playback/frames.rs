//! The frame headers of MP3 and ADTS files. Those have no index, so where a frame
//! starts and what time it plays is only known from the frames themselves.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Mpeg,
    Adts,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Header {
    pub kind: Kind,
    /// In bytes, with the header.
    pub length: usize,
    /// Samples per channel.
    pub samples: u64,
    pub rate: u32,
    /// Bytes per frame when every frame has this bitrate. Frames are whole bytes, so
    /// single ones differ from it by less than one.
    pub steady: Option<f64>,
    /// Bytes per frame at the lowest bitrate that the format has.
    pub least: f64,
    /// What all frames of one file share.
    signature: u32,
}

const RATES: [u32; 3] = [44_100, 48_000, 32_000];
const ADTS_RATES: [u32; 13] = [
    96_000, 88_200, 64_000, 48_000, 44_100, 32_000, 24_000, 22_050, 16_000, 12_000, 11_025, 8_000,
    7_350,
];
/// In kbps, from index 1.
const BITRATES: [[u32; 14]; 5] = [
    [
        32, 64, 96, 128, 160, 192, 224, 256, 288, 320, 352, 384, 416, 448,
    ],
    [
        32, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384,
    ],
    [
        32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
    ],
    [
        32, 48, 56, 64, 80, 96, 112, 128, 144, 160, 176, 192, 224, 256,
    ],
    [8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160],
];

impl Header {
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        let bytes: &[u8; 6] = bytes.first_chunk()?;
        let word = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        if word >> 20 == 0xFFF && (word >> 17) & 3 == 0 {
            return Self::adts(word, bytes);
        }
        Self::mpeg(word)
    }

    fn adts(word: u32, bytes: &[u8; 6]) -> Option<Self> {
        let rate = *ADTS_RATES.get((word >> 10 & 15) as usize)?;
        let length =
            ((word & 3) as usize) << 11 | usize::from(bytes[4]) << 3 | usize::from(bytes[5]) >> 5;
        (length > 7).then_some(Self {
            kind: Kind::Adts,
            length,
            samples: 1024,
            rate,
            steady: None,
            least: 8.0,
            // Everything up to the channels.
            signature: word >> 6,
        })
    }

    fn mpeg(word: u32) -> Option<Self> {
        let (version, layer) = (word >> 19 & 3, 4 - (word >> 17 & 3));
        if word >> 21 != 0x7FF || version == 1 || layer == 4 {
            return None;
        }
        let first = version == 3;
        let table = match (first, layer) {
            (true, layer) => layer as usize - 1,
            (false, 1) => 3,
            (false, _) => 4,
        };
        let bitrate = (word >> 12 & 15).checked_sub(1)? as usize;
        let bitrates = BITRATES.get(table)?;
        let bitrate = *bitrates.get(bitrate)?;
        let halvings = match version {
            3 => 0,
            2 => 1,
            _ => 2,
        };
        let rate = RATES.get((word >> 10 & 3) as usize)? >> halvings;
        let (samples, slot) = match (layer, first) {
            (1, _) => (384, 4),
            (3, false) => (576, 1),
            _ => (1152, 1),
        };
        let per_frame = |kbps: u32| (samples * u64::from(kbps) * 125) as f64 / f64::from(rate);
        let steady = per_frame(bitrate);
        let slots = (steady / slot as f64) as usize + (word >> 9 & 1) as usize;
        let mono = u32::from(word >> 6 & 3 == 3);
        Some(Self {
            kind: Kind::Mpeg,
            length: slots * slot,
            samples,
            rate,
            steady: Some(steady),
            least: per_frame(bitrates[0]),
            // The version, layer and sample rate.
            signature: (word >> 17) << 3 | (word >> 10 & 3) << 1 | mono,
        })
    }

    pub fn belongs_with(&self, other: &Self) -> bool {
        self.kind == other.kind && self.signature == other.signature
    }
}

/// The first frame in `bytes`, one of `like` if given. Audio can look like a header, so
/// another frame has to follow it, unless `bytes` goes no further.
pub(super) fn find(bytes: &[u8], like: Option<&Header>) -> Option<(usize, Header)> {
    (0..bytes.len()).find_map(|at| {
        let header = Header::parse(&bytes[at..])?;
        let next = at + header.length;
        let followed = match bytes.get(next..).filter(|rest| rest.len() >= 6) {
            Some(rest) => Header::parse(rest).is_some_and(|next| next.belongs_with(&header)),
            None => like.is_some(),
        };
        let fits = like.is_none_or(|like| like.belongs_with(&header));
        (followed && fits).then_some((at, header))
    })
}

/// Frames that follow each other from the start of `bytes`.
#[derive(Default)]
pub(super) struct Run {
    pub count: u64,
    pub bytes: u64,
    /// Bytes per frame when that is the same all through. See [`Header::steady`].
    pub steady: Option<f64>,
}

impl Run {
    pub fn of(bytes: &[u8]) -> Self {
        let mut run = Self::default();
        let mut first: Option<Header> = None;
        let mut same_length = true;
        while let Some(header) = bytes.get(run.bytes as usize..).and_then(Header::parse) {
            let first = first.get_or_insert(header);
            if !first.belongs_with(&header) {
                break;
            }
            run.steady = match run.count {
                0 => header.steady,
                _ => run.steady.filter(|_| header.steady == first.steady),
            };
            same_length &= header.length == first.length;
            run.count += 1;
            run.bytes += header.length as u64;
        }
        // Some encoders never add the byte that makes up for the rounding. Over an hour
        // that is several seconds.
        run.steady = run.steady.and_then(|steady| {
            let off = run.bytes as f64 - steady * run.count as f64;
            let average = run.bytes as f64 / run.count as f64;
            if off.abs() < 4.0 {
                Some(steady)
            } else {
                same_length.then_some(average)
            }
        });
        run
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_are_as_long_as_their_headers_say() {
        let header = |bytes: [u8; 4]| Header::parse(&[bytes.as_slice(), &[0; 2]].concat());
        // 128 kbps at 44.1 kHz without and with a padding byte, then 16 kbps at 22.05 kHz.
        let plain = header([0xFF, 0xFB, 0x90, 0xC4]).unwrap_or_else(|| unreachable!());
        assert_eq!(
            (plain.length, plain.samples, plain.rate),
            (417, 1152, 44_100)
        );
        let padded = header([0xFF, 0xFB, 0x92, 0xC4]).unwrap_or_else(|| unreachable!());
        assert_eq!(padded.length, 418);
        assert!(padded.belongs_with(&plain));
        let low = header([0xFF, 0xF3, 0x20, 0xC4]).unwrap_or_else(|| unreachable!());
        assert_eq!((low.length, low.samples, low.rate), (52, 576, 22_050));
        assert!(!low.belongs_with(&plain));
        // Free format, a reserved bitrate, sample rate, version and layer, and no sync.
        for bad in [
            [0xFF, 0xFB, 0x00, 0],
            [0xFF, 0xFB, 0xF0, 0],
            [0xFF, 0xFB, 0x9C, 0],
            [0xFF, 0xEB, 0x90, 0],
            [0xFF, 0xE1, 0x90, 0],
            [0xFF, 0x1B, 0x90, 0],
        ] {
            assert_eq!(header(bad), None, "{bad:x?}");
        }
    }

    #[test]
    fn bytes_that_only_look_like_a_header_are_passed_over() {
        let mut bytes = vec![0xFF, 0xFB, 0x90, 0xC4, 1, 2, 3];
        let start = bytes.len();
        for _ in 0..3 {
            let at = bytes.len();
            bytes.extend([0xFF, 0xFB, 0x90, 0xC4]);
            bytes.resize(at + 417, 0);
        }
        assert_eq!(find(&bytes, None).map(|(at, _)| at), Some(start));
        let run = Run::of(&bytes[start..]);
        assert_eq!((run.count, run.bytes), (3, 3 * 417));
        assert_eq!(find(&bytes[..start], None), None);
    }

    #[test]
    fn frames_without_padding_are_as_long_as_they_are() {
        let file = |padded: &dyn Fn(usize) -> bool| {
            let mut bytes = Vec::new();
            for i in 0..38 {
                let at = bytes.len();
                let padding = usize::from(padded(i));
                bytes.extend([0xFF, 0xFB, 0x90 | (padding as u8) << 1, 0xC4]);
                bytes.resize(at + 417 + padding, 0);
            }
            Run::of(&bytes).steady
        };
        assert_eq!(file(&|_| false), Some(417.0));
        let exact = 1152.0 * 128_000.0 / 8.0 / 44_100.0;
        // 47 of 49 frames have it.
        assert_eq!(file(&|i| i % 49 > 1), Some(exact));
    }
}
