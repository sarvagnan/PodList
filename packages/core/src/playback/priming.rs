//! Which part of an MP4's audio is the recording. An encoder puts silence before it and
//! fills up the last packet. The file says how much, and Symphonia plays it all.

use std::io;
use std::ops::Range;

/// Reads up to so many bytes from a place in the file, fewer only at its end.
pub(super) type Window<'a> = &'a dyn Fn(u64, usize) -> io::Result<Vec<u8>>;

/// An edit list with more than this is no longer about padding.
const MOST_EDITS: usize = 8;
/// iTunes' own note can be older than the audio. Its padding is less than this.
const MOST_PADDING: u64 = 8_192;

/// In units of the track's time base, from the start of its first packet.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct Recording {
    pub start: u64,
    pub end: Option<u64>,
}

struct Atom {
    name: [u8; 4],
    body: Range<u64>,
}

fn number(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0, |n, &b| n << 8 | u64::from(b))
}

fn atom(read: Window, at: u64) -> io::Result<Option<Atom>> {
    let head = read(at, 16)?;
    let Some((&size, rest)) = head.split_first_chunk::<4>() else {
        return Ok(None);
    };
    let Some(&name) = rest.first_chunk() else {
        return Ok(None);
    };
    let (header, size) = match (number(&size), head.get(8..16)) {
        (0, _) => (8, u64::MAX - at),
        (1, Some(long)) => (16, number(long)),
        (size, _) => (8, size),
    };
    let end = at.checked_add(size).filter(|_| size >= header);
    Ok(end.map(|end| Atom {
        name,
        body: at + header..end,
    }))
}

/// The atom called `name` in `place`, after `skip` others that are too.
fn find(
    read: Window,
    place: &Range<u64>,
    name: &[u8; 4],
    mut skip: usize,
) -> io::Result<Option<Range<u64>>> {
    let mut at = place.start;
    while at < place.end {
        let Some(atom) = atom(read, at)? else { break };
        if atom.name == *name {
            if skip == 0 {
                return Ok(Some(atom.body));
            }
            skip -= 1;
        }
        at = atom.body.end;
    }
    Ok(None)
}

/// Whether the file describes its audio before it, so that it can play as it arrives.
pub(super) fn describes_first(read: Window) -> io::Result<bool> {
    let mut at = 0;
    while let Some(atom) = atom(read, at)? {
        match &atom.name {
            b"moov" => return Ok(true),
            b"mdat" | b"moof" => return Ok(false),
            _ => at = atom.body.end,
        }
    }
    Ok(false)
}

impl Recording {
    /// From the edit list of the `track`-th track. None without one, or when it does more
    /// than leave out the start and end.
    pub fn from_edits(read: Window, track: usize, timescale: u32) -> io::Result<Option<Self>> {
        let Some(movie) = find(read, &(0..u64::MAX), b"moov", 0)? else {
            return Ok(None);
        };
        let mut place = movie.clone();
        for (name, skip) in [(b"trak", track), (b"edts", 0), (b"elst", 0)] {
            match find(read, &place, name, skip)? {
                Some(found) => place = found,
                None => return Ok(None),
            }
        }
        let list = read(place.start, 8 + 20 * MOST_EDITS)?;
        let mut movie_scale = 0;
        if let Some(header) = find(read, &movie, b"mvhd", 0)? {
            let header = read(header.start, 24)?;
            let at = if header.first() == Some(&1) { 20 } else { 12 };
            movie_scale = number(header.get(at..at + 4).unwrap_or_default());
        }
        Ok(Self::parse_edits(&list, timescale, movie_scale))
    }

    fn parse_edits(list: &[u8], timescale: u32, movie_scale: u64) -> Option<Self> {
        let (head, entries) = list.split_first_chunk::<8>()?;
        let wide = head[0] == 1;
        let width = if wide { 8 } else { 4 };
        let count = number(&head[4..]) as usize;
        if count > MOST_EDITS {
            return None;
        }
        let mut found = None;
        for entry in entries.chunks_exact(2 * width + 4).take(count) {
            let (duration, rest) = entry.split_at(width);
            let (start, rate) = rest.split_at(width);
            // It waits before it plays anything. The clock starts after that.
            if start.iter().all(|&b| b == 0xFF) {
                continue;
            }
            if found.is_some() || rate != [0, 1, 0, 0] || start[0] & 0x80 != 0 {
                return None;
            }
            let (start, duration) = (number(start), number(duration));
            // Files in fragments don't know it yet, and say 0.
            let length = (u128::from(duration) * u128::from(timescale))
                .checked_div(u128::from(movie_scale))
                .and_then(|length| u64::try_from(length).ok())
                .filter(|&length| length > 0);
            found = Some(Self {
                start,
                end: length.and_then(|length| start.checked_add(length)),
            });
        }
        found
    }

    /// From iTunes' `iTunSMPB`, which counts samples in hexadecimal: something unused, the
    /// silence before the audio, that after it, and the audio.
    pub fn from_itunes(note: &str, timescale: u32, rate: u32) -> Option<Self> {
        let mut numbers = note
            .split_whitespace()
            .map(|n| u64::from_str_radix(n, 16).ok());
        let (_, start, _) = (numbers.next()??, numbers.next()??, numbers.next()??);
        let length = numbers.next()??;
        let scaled = |samples: u64| {
            let units = u128::from(samples) * u128::from(timescale);
            u64::try_from(units / u128::from(rate.max(1))).ok()
        };
        if start == 0 || start > MOST_PADDING || length == 0 {
            return None;
        }
        Some(Self {
            start: scaled(start)?,
            end: Some(scaled(start.checked_add(length)?)?),
        })
    }

    /// Fit it to a track of this length. That can be unknown. A note is not binding.
    pub fn within(mut self, length: Option<u64>, noted: bool) -> Self {
        let Some(length) = length else {
            // The end is then only a guess, and mustn't end the audio.
            self.end = None;
            return self;
        };
        if self.start >= length {
            return Self::default();
        }
        self.end = self
            .end
            .map(|end| end.min(length))
            .filter(|end| !noted || end + MOST_PADDING >= length);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edits(entries: &[(u32, i32, u32)]) -> Vec<u8> {
        let mut out = vec![0; 4];
        out.extend((entries.len() as u32).to_be_bytes());
        for (duration, start, rate) in entries {
            out.extend(duration.to_be_bytes());
            out.extend(start.to_be_bytes());
            out.extend(rate.to_be_bytes());
        }
        out
    }

    const NORMAL: u32 = 0x1_0000;

    #[test]
    fn an_edit_list_says_where_the_recording_is() {
        let parse = |entries: &[_]| Recording::parse_edits(&edits(entries), 44_100, 1_000);
        let recording = |start, end| Some(Recording { start, end });
        assert_eq!(
            parse(&[(2_000, 1_024, NORMAL)]),
            recording(1_024, Some(89_224))
        );
        assert_eq!(parse(&[(0, 1_024, NORMAL)]), recording(1_024, None));
        // Nothing for 40 ms, then the audio.
        let delayed = [(40, -1, NORMAL), (2_000, 1_024, NORMAL)];
        assert_eq!(parse(&delayed), parse(&delayed[1..]));
        // These put parts together or change the speed, and so does nothing here.
        assert_eq!(parse(&[(9, 0, NORMAL), (9, 50, NORMAL)]), None);
        assert_eq!(parse(&[(9, 0, NORMAL / 2)]), None);
        assert_eq!(parse(&[(9, 0, NORMAL); 9]), None);
        assert_eq!(parse(&[(9, -7, NORMAL)]), None);
        assert_eq!(parse(&[]), None);
        assert_eq!(Recording::parse_edits(&[0; 5], 44_100, 1_000), None);

        let mut wide = vec![1, 0, 0, 0, 0, 0, 0, 1];
        wide.extend(2_000u64.to_be_bytes());
        wide.extend(2_112u64.to_be_bytes());
        wide.extend(NORMAL.to_be_bytes());
        let long = Recording::parse_edits(&wide, 44_100, 1_000);
        assert_eq!(long, recording(2_112, Some(90_312)));
        let unknown = Recording::parse_edits(&wide, 44_100, 0);
        assert_eq!(unknown, recording(2_112, None));
    }

    #[test]
    fn itunes_says_where_the_recording_is() {
        let note = " 00000000 00000840 000002F4 00000000000204CC 00000000 00000000";
        let found = Recording::from_itunes(note, 44_100, 44_100);
        assert_eq!(
            found,
            Some(Recording {
                start: 2_112,
                end: Some(134_412)
            })
        );
        for bad in [
            "",
            " 0 840",
            " 0 0 0 0",
            " 0 zz 0 9",
            " 0 FFFFFF 0 9",
            " 0 840 0 FFFFFFFFFFFFFFFF",
        ] {
            assert_eq!(Recording::from_itunes(bad, 44_100, 44_100), None, "{bad}");
        }
        let fit = |length, noted| found.map(|f| f.within(length, noted).end);
        assert_eq!(fit(Some(135_168), true), Some(Some(134_412)));
        assert_eq!(fit(Some(134_400), true), Some(Some(134_400)));
        assert_eq!(fit(None, true), Some(None));
        // Far more follows than any padding. An edit list may leave that out.
        assert_eq!(fit(Some(200_000), true), Some(None));
        assert_eq!(fit(Some(200_000), false), Some(Some(134_412)));
        let all = found.map(|f| f.within(Some(2_000), true));
        assert_eq!(all, Some(Recording::default()));
    }

    #[test]
    fn damaged_atoms_end_the_search() {
        for bytes in [
            &b""[..],
            b"\0\0\0\x04moov",
            b"\0\0\0\x01moov",
            b"\0\0\0\x08free",
        ] {
            let read = |at: u64, limit: usize| {
                let rest = bytes.get(at as usize..).unwrap_or_default();
                Ok(rest[..rest.len().min(limit)].to_vec())
            };
            assert!(
                !describes_first(&read).is_ok_and(|first| first),
                "{bytes:?}"
            );
            let found = Recording::from_edits(&read, 0, 1);
            assert!(found.is_ok_and(|found| found.is_none()), "{bytes:?}");
        }
    }
}
