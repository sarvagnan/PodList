//! Which byte of an MP3 plays when, as far as anything in the file tells.
//!
//! A `Xing` table has the place of 99 frames, rounded down to 256ths of the file. In an
//! hour that is 14 seconds, far more than the average frame is wrong by when a file is
//! alike all through. So the table only gives limits here, and between those the line is
//! as straight as it can be.

/// A point in the file: frames and bytes before it, from where its first frame starts.
type Point = (f64, f64);

/// Straight lines from point to point, and on past the last one.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Places(Vec<Point>);

impl Places {
    pub fn even(bytes_per_frame: f64) -> Self {
        Self(vec![(0.0, 0.0), (1.0, bytes_per_frame)])
    }

    /// Each stretch has a length in bytes, and bytes per frame.
    pub fn stretches(stretches: &[(f64, f64)]) -> Self {
        let mut points = vec![(0.0, 0.0)];
        let mut at = (0.0, 0.0);
        for &(bytes, per_frame) in stretches {
            at = (at.0 + bytes / per_frame, at.1 + bytes);
            points.push(at);
        }
        Self(points)
    }

    pub fn byte(&self, frame: f64) -> f64 {
        let ((x, y), (to_x, to_y)) = self.line(self.0.partition_point(|p| p.0 <= frame));
        y + (frame - x) * (to_y - y) / (to_x - x)
    }

    pub fn frame(&self, byte: f64) -> f64 {
        let ((x, y), (to_x, to_y)) = self.line(self.0.partition_point(|p| p.1 <= byte));
        x + (byte - y) * (to_x - x) / (to_y - y)
    }

    fn line(&self, to: usize) -> (Point, Point) {
        let to = to.clamp(1, self.0.len() - 1);
        (self.0[to - 1], self.0[to])
    }

    /// None when a line would go nowhere, and a place on it could be any.
    fn checked(points: Vec<Point>) -> Option<Self> {
        let rises = |p: &[Point]| p[1].0 - p[0].0 > 1e-6 && p[1].1 - p[0].1 > 1e-6;
        (points.len() > 1 && points.windows(2).all(rises)).then_some(Self(points))
    }
}

/// The tag in the frame before the audio.
#[derive(Debug, PartialEq)]
pub(super) struct Tag {
    /// Without its own.
    frames: u64,
    /// With its own.
    bytes: Option<u64>,
    /// It is from a variable bitrate.
    pub variable: bool,
    table: Table,
}

#[derive(Debug, PartialEq)]
enum Table {
    None,
    /// In 256ths of the file. Some encoders are known to pick the frames their own way.
    Percent {
        places: Vec<u8>,
        sampled: bool,
    },
    /// Bytes from one point to the next, each so many frames after the one before.
    Steps {
        frames: u64,
        bytes: Vec<u64>,
    },
}

/// Numbers from the start of a tag.
struct Fields<'a>(&'a [u8]);

impl Fields<'_> {
    fn next(&mut self, bytes: usize) -> Option<u64> {
        let (number, rest) = self.0.split_at_checked(bytes)?;
        self.0 = rest;
        Some(number.iter().fold(0, |n, &b| n << 8 | u64::from(b)))
    }
}

impl Tag {
    pub fn parse(frame: &[u8]) -> Option<Self> {
        // It is after the frame's header and side information.
        let (at, name) = (4..=36).find_map(|at| {
            let name = frame.get(at..at + 4)?;
            [b"Xing", b"Info", b"VBRI"]
                .contains(&name.first_chunk()?)
                .then_some((at, name))
        })?;
        let mut fields = Fields(&frame[at + 4..]);
        if name == b"VBRI" {
            // Its version, delay and quality.
            fields.next(6)?;
            let (bytes, frames) = (fields.next(4)?, fields.next(4)?);
            let (count, scale, width) = (fields.next(2)?, fields.next(2)?, fields.next(2)?);
            let step = fields.next(2)?;
            let steps = (0..count).map(|_| Some(fields.next(width as usize)? * scale));
            let steps = steps.collect::<Option<Vec<_>>>();
            return Some(Self {
                frames,
                bytes: Some(bytes),
                variable: true,
                table: match steps.filter(|_| (1..=4).contains(&width)) {
                    Some(bytes) => Table::Steps {
                        frames: step,
                        bytes,
                    },
                    None => Table::None,
                },
            });
        }
        let flags = fields.next(4)?;
        let mut field = |flag: u64| (flags & flag != 0).then(|| fields.next(4)).flatten();
        let (frames, bytes) = (field(1)?, field(2));
        let mut table = Table::None;
        if flags & 4 != 0
            && let Some((places, rest)) = fields.0.split_at_checked(100)
        {
            let encoder = rest.get(if flags & 8 == 0 { 0..4 } else { 4..8 });
            let sampled = [&b"LAME"[..], b"Lavf", b"Lavc"]
                .map(Some)
                .contains(&encoder);
            table = Table::Percent {
                places: places.to_vec(),
                sampled,
            };
        }
        Some(Self {
            frames,
            bytes: bytes.filter(|&bytes| bytes > 0),
            variable: name == b"Xing",
            table,
        })
    }

    /// Bytes per frame. `own` is how long the tag's frame is, and `rest` what follows it.
    pub fn average(&self, own: u64, rest: Option<u64>) -> Option<f64> {
        let bytes = self
            .bytes
            .and_then(|bytes| bytes.checked_sub(own))
            .or(rest)?;
        (self.frames > 0 && bytes > 0).then_some(bytes as f64 / self.frames as f64)
    }

    /// From its table, if that is about a file as long as this one.
    pub fn places(&self, own: u64, rest: Option<u64>) -> Option<Places> {
        let real = rest.map(|rest| (own + rest) as f64);
        let bytes = self.bytes.map(|bytes| bytes as f64).or(real)?;
        if self.frames == 0 || real.is_some_and(|real| (bytes / real - 1.0).abs() > 0.01) {
            return None;
        }
        let (own, frames) = (own as f64, self.frames as f64);
        let end = (frames, bytes - own);
        match &self.table {
            Table::None => None,
            Table::Percent { places, sampled } => {
                // The last percent never has half of the audio.
                if !places.is_sorted() || places.last().is_none_or(|&last| last < 128) {
                    return None;
                }
                let part = bytes / 256.0;
                let limits = places.iter().enumerate().skip(1).filter_map(|(i, &place)| {
                    let frame = if *sampled {
                        sampled_frame(i as u64, self.frames)? as f64
                    } else {
                        frames * i as f64 / 100.0
                    };
                    let low = f64::from(place) * part - own;
                    // LAME leaves the tag's own frame out, and FFmpeg doesn't.
                    Some((frame, low.max(0.0), low + part + own))
                });
                Places::checked(straightest(limits, end))
            }
            Table::Steps {
                frames: step,
                bytes: steps,
            } => {
                let total = steps.iter().sum::<u64>() as f64;
                if (total / bytes - 1.0).abs() > 0.01 {
                    return None;
                }
                // Whether the tag's own frame counts differs. The sum tells.
                let mut at = (0.0, (bytes - total).clamp(0.0, own) - own);
                let mut points = vec![(0.0, 0.0)];
                for &bytes in steps {
                    at = (at.0 + *step as f64, at.1 + bytes as f64);
                    if at.0 < end.0 && at.1 < end.1 {
                        points.push(at);
                    }
                }
                points.push(end);
                Places::checked(points)
            }
        }
    }
}

/// LAME and FFmpeg note the size so far after every so many frames. When they have 400
/// notes they drop every other one and note half as often. An entry in the table is the
/// note at that percentage of them, so it is up to 1/200 of the file late.
fn sampled_frame(percent: u64, frames: u64) -> Option<u64> {
    let mut every = 1;
    while frames / every >= 400 {
        every *= 2;
    }
    let place = percent * (frames / every);
    // LAME finds this in floating point, and can be one off when it comes out even.
    (!place.is_multiple_of(100)).then_some((place / 100 + 1) * every)
}

/// The shortest way from 0 to `end` that goes past every frame in `limits` between its
/// two bytes.
fn straightest(limits: impl Iterator<Item = (f64, f64, f64)>, end: Point) -> Vec<Point> {
    let mut gates: Vec<_> = limits.filter(|gate| gate.0 < end.0).collect();
    gates.push((end.0, end.1, end.1));
    let mut points = vec![(0.0, 0.0)];
    let mut next = 0;
    while next < gates.len() {
        let from = points[points.len() - 1];
        // The flattest and steepest line that passes, and the gate that limits it.
        let mut flattest = (f64::NEG_INFINITY, next);
        let mut steepest = (f64::INFINITY, next);
        let mut bend = None;
        for (i, &(frame, low, high)) in gates.iter().enumerate().skip(next) {
            if frame <= from.0 {
                continue;
            }
            let slope = |byte: f64| (byte - from.1) / (frame - from.0);
            if slope(low) > steepest.0 {
                let (frame, _, high) = gates[steepest.1];
                bend = Some((steepest.1, (frame, high)));
                break;
            }
            if slope(high) < flattest.0 {
                let (frame, low, _) = gates[flattest.1];
                bend = Some((flattest.1, (frame, low)));
                break;
            }
            if slope(low) >= flattest.0 {
                flattest = (slope(low), i);
            }
            if slope(high) <= steepest.0 {
                steepest = (slope(high), i);
            }
        }
        let (gate, point) = bend.unwrap_or((gates.len() - 1, end));
        points.push(point);
        next = gate + 1;
    }
    points
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_only_bends_where_it_has_to() {
        let path = |limits: &[_]| straightest(limits.iter().copied(), (4.0, 40.0));
        let wide = [(1.0, 0.0, 20.0), (2.0, 10.0, 30.0), (3.0, 20.0, 35.0)];
        assert_eq!(path(&wide), [(0.0, 0.0), (4.0, 40.0)]);
        let below = [(1.0, 0.0, 5.0), (2.0, 0.0, 12.0), (3.0, 0.0, 30.0)];
        assert_eq!(
            path(&below),
            [(0.0, 0.0), (1.0, 5.0), (2.0, 12.0), (4.0, 40.0)][..].to_vec()
        );
        let above = [(1.0, 25.0, 30.0), (2.0, 26.0, 40.0)];
        assert_eq!(path(&above), [(0.0, 0.0), (1.0, 25.0), (4.0, 40.0)]);
        // Two limits for one frame, and one past the end.
        let odd = [(1.0, 25.0, 30.0), (1.0, 0.0, 9.0), (9.0, 0.0, 1.0)];
        assert_eq!(path(&odd).last(), Some(&(4.0, 40.0)));
    }

    #[test]
    fn a_place_is_the_same_in_frames_and_in_bytes() {
        let places = Places::stretches(&[(1_000.0, 100.0), (4_000.0, 200.0)]);
        for (frame, byte) in [
            (0.0, 0.0),
            (5.0, 500.0),
            (10.0, 1e3),
            (20.0, 3e3),
            (40.0, 7e3),
        ] {
            assert_eq!((places.byte(frame), places.frame(byte)), (byte, frame));
        }
    }

    fn xing(frames: u32, bytes: u32, places: &[u8]) -> Vec<u8> {
        let mut out = vec![0; 21];
        out.extend(b"Xing\0\0\0\x07");
        out.extend(frames.to_be_bytes());
        out.extend(bytes.to_be_bytes());
        out.extend(places);
        out.extend(b"Lavc");
        out
    }

    #[test]
    fn a_damaged_or_foreign_table_is_not_used() {
        let even: Vec<u8> = (0..100u32).map(|i| (i * 256 / 100) as u8).collect();
        let whole = xing(10_000, 4_000_400, &even);
        let tag = Tag::parse(&whole);
        let places = |rest| tag.as_ref().and_then(|tag| tag.places(400, Some(rest)));
        assert!(places(4_000_000).is_some_and(|p| (p.byte(5e3) / 2e6 - 1.0).abs() < 0.01));
        assert!(places(5_000_000).is_none() && places(3_000_000).is_none());
        assert_eq!(tag.as_ref().and_then(|t| t.average(400, None)), Some(400.0));
        for end in 0..whole.len() {
            if let Some(tag) = Tag::parse(&whole[..end]) {
                let _ = tag.places(400, Some(4_000_000));
            }
        }
        let mut back = even;
        back[50] = 0;
        for bad in [&back[..], &[0; 100], &[255; 100]] {
            let tag = Tag::parse(&xing(10_000, 4_000_400, bad));
            let places = tag.and_then(|tag| tag.places(400, Some(4_000_000)));
            // The line stays inside the file whatever the table says.
            if let Some(p) = places {
                assert!((0..=10_000).all(|f| (0.0..=4e6 + 1.0).contains(&p.byte(f64::from(f)))));
            }
        }
        assert!(Tag::parse(&xing(0, 0, &[0; 100])).is_some_and(|t| t.average(1, None).is_none()));
    }
}
