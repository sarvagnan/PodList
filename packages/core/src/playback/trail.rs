//! Where the frames are that were counted, in a file that doesn't say.
//!
//! Frames counted from the first one have their exact number. A seek too far past those
//! has to guess where it lands, and frames counted from there are as wrong as the guess.
//! They still have the right distance to each other, so going back to them is not another
//! guess.

use super::seek_table::Places;

/// How often a frame is noted, in bytes.
const EVERY: u64 = 64 * 1024;

/// A frame's number, and its first byte from where the first frame starts.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct Point {
    pub frame: u64,
    pub byte: u64,
}

pub(super) struct Trail {
    places: Places,
    /// Bytes from the first frame to the end of the file.
    length: u64,
    /// Counted from the first frame.
    counted: Vec<Point>,
    /// Counted from the last guess, if there was one.
    guessed: Vec<Point>,
    /// The reader is on `guessed`.
    on_guess: bool,
    /// Frames in the file, by `places`.
    estimate: f64,
    /// Frames in the file, counted from the first to the last.
    total: Option<u64>,
    /// The number of the last frame as counted from the guess to the end of the file.
    tail: Option<u64>,
}

impl Trail {
    pub fn new(places: Places, length: u64) -> Self {
        Self {
            estimate: places.frame(length as f64),
            places,
            length,
            counted: vec![Point::default()],
            guessed: Vec::new(),
            on_guess: false,
            total: None,
            tail: None,
        }
    }

    /// A better look at the file than the one it began with.
    pub fn look(&mut self, places: Places) {
        self.places = places;
        let counted = self.counted.last().copied().unwrap_or_default();
        self.estimate_from(counted, 0.0);
    }

    pub fn length(&self) -> u64 {
        self.length
    }

    pub fn on_guess(&self) -> bool {
        self.on_guess
    }

    /// Where the audio ends by the clock that the reader is on.
    pub fn end(&self) -> f64 {
        let counted = if self.on_guess { self.tail } else { self.total };
        counted.map_or(self.estimate, |end| end as f64)
    }

    /// Every frame between the reader and the end was counted, so the time left is exact
    /// even if the clock isn't.
    pub fn knows_rest(&self) -> bool {
        if self.on_guess {
            self.tail.is_some()
        } else {
            self.total.is_some()
        }
    }

    fn run(&self, guess: bool) -> &Vec<Point> {
        if guess { &self.guessed } else { &self.counted }
    }

    /// The last noted frame that isn't after this one, and whether it is from a guess.
    pub fn before(&self, frame: u64) -> (Point, bool) {
        let guess = self.guessed.first().is_some_and(|p| p.frame <= frame);
        let run = self.run(guess);
        let next = run.partition_point(|p| p.frame <= frame);
        (run[next.max(1) - 1], guess)
    }

    /// This one isn't a frame after all. Something else was between those before it.
    pub fn forget(&mut self, point: Point, guess: bool) {
        let run = if guess {
            &mut self.guessed
        } else {
            &mut self.counted
        };
        run.retain(|p| p.frame < point.frame || p.frame == 0);
    }

    /// Whether the frames up to this one were counted before.
    pub fn covers(&self, frame: u64) -> bool {
        let (_, guess) = self.before(frame);
        self.run(guess).last().is_some_and(|p| p.frame >= frame)
    }

    /// The reader goes on from a noted frame.
    pub fn follow(&mut self, guess: bool) {
        self.on_guess = guess;
    }

    /// The reader got to this frame.
    pub fn pass(&mut self, point: Point) {
        let on_guess = self.on_guess;
        self.note(point, on_guess);
    }

    /// A frame counted on from a noted one.
    pub fn note(&mut self, point: Point, guess: bool) {
        if !guess
            && let Some(start) = self.guessed.first()
            && (point.frame >= start.frame || point.byte >= start.byte)
        {
            // Now it is known what the guess was about.
            self.guessed.clear();
            self.tail = None;
        }
        let run = if guess {
            &mut self.guessed
        } else {
            &mut self.counted
        };
        let last = run.last().copied().unwrap_or_default();
        if point.frame > last.frame && point.byte >= last.byte + EVERY {
            run.push(point);
        }
    }

    /// The reader starts at this byte, whose frame is a guess. No later than `latest`.
    pub fn land(&mut self, byte: u64, latest: u64) -> Point {
        let frame = self.frame(byte as f64, latest).round().max(1.0) as u64;
        self.land_at(byte, frame.min(latest))
    }

    /// A new relative run, including when a local bitrate refined the map.
    pub fn land_at(&mut self, byte: u64, frame: u64) -> Point {
        let point = Point { frame, byte };
        self.guessed = vec![point];
        self.on_guess = true;
        self.tail = None;
        point
    }

    /// Where this frame should start. Past the last byte when it is after the end.
    pub fn byte(&self, frame: u64) -> f64 {
        let (from, scale) = self.line(frame);
        let places = &self.places;
        let bytes = places.byte(frame as f64) - places.byte(from.frame as f64);
        from.byte as f64 + bytes * scale
    }

    /// The other way round, for a byte that was found near `near`.
    fn frame(&self, byte: f64, near: u64) -> f64 {
        let (from, scale) = self.line(near);
        let start = self.places.byte(from.frame as f64);
        self.places.frame(start + (byte - from.byte as f64) / scale)
    }

    /// `places` is bent so that it goes through what was counted on both sides.
    fn line(&self, frame: u64) -> (Point, f64) {
        let guess = self.guessed.first().is_some_and(|p| p.frame <= frame);
        let from = self.run(guess).last().copied().unwrap_or_default();
        let (to_frame, to_byte) = match self.guessed.first() {
            Some(next) if !guess => (next.frame as f64, next.byte as f64),
            _ => (self.end(), self.length as f64),
        };
        let start = self.places.byte(from.frame as f64);
        let places = self.places.byte(to_frame) - start;
        let bytes = to_byte - from.byte as f64;
        let real = to_frame > from.frame as f64 && places > 0.0 && bytes > 0.0;
        (from, if real { bytes / places } else { 1.0 })
    }

    /// What is left by `places` from here on. True when that moves the end by more than
    /// `least` frames.
    pub fn estimate_from(&mut self, at: Point, least: f64) -> bool {
        let places = &self.places;
        let rest = places.frame(self.length as f64) - places.frame(at.byte as f64);
        let end = at.frame as f64 + rest.max(0.0);
        let moved = (end - self.estimate).abs() >= least;
        if moved {
            self.estimate = end;
        }
        moved
    }

    /// The last frame was counted from where the reader is.
    pub fn reached_end(&mut self, frame: u64) {
        if self.on_guess {
            self.tail = Some(frame);
        } else {
            self.total = Some(frame);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIB: u64 = 1024 * 1024;

    fn at(frame: u64, byte: u64) -> Point {
        Point { frame, byte }
    }

    /// 100 bytes per frame by the first look, and 10 MiB.
    fn trail() -> Trail {
        Trail::new(Places::even(100.0), 10 * MIB)
    }

    #[test]
    fn a_guess_is_between_what_was_counted_and_the_end() {
        let mut trail = trail();
        assert_eq!(trail.byte(1_000), 100_000.0);
        // Twice as many bytes as thought.
        for i in 1..=10 {
            trail.pass(at(i * 1_000, i * 200_000));
        }
        assert_eq!(trail.before(3_500), (at(3_000, 600_000), false));
        assert!(trail.covers(9_999) && !trail.covers(10_001));
        assert_eq!(trail.byte(10_000), 2_000_000.0);
        let end = trail.end() as u64;
        assert!((trail.byte(end) - 10.0 * MIB as f64).abs() < 200.0);
        let middle = trail.byte(50_000);
        assert!((5.0e6..7.0e6).contains(&middle), "{middle}");
        // And back again.
        let point = trail.land(middle as u64, 50_000);
        assert!(point.frame.abs_diff(50_000) <= 1, "{point:?}");
        assert!(trail.on_guess() && !trail.knows_rest());
    }

    #[test]
    fn going_back_to_a_guess_is_not_another_one() {
        let mut trail = trail();
        let start = trail.land(5_000_000, 50_000);
        assert_eq!(start.frame, 50_000);
        trail.pass(at(51_000, 5_200_000));
        assert_eq!(trail.before(50_900), (start, true));
        assert_eq!(trail.before(51_100), (at(51_000, 5_200_000), true));
        assert_eq!(trail.before(49_999), (Point::default(), false));
        // Before it, a guess ends where that one starts.
        assert!(trail.byte(49_999) < 5_000_000.0);
        // Playing up to it from the first frame settles it.
        trail.follow(false);
        trail.pass(at(40_000, 5_000_000));
        assert_eq!(trail.before(50_900), (at(40_000, 5_000_000), false));
    }

    #[test]
    fn the_end_belongs_to_the_clock_it_was_counted_by() {
        let mut trail = trail();
        trail.land(9_000_000, 90_000);
        trail.reached_end(100_000);
        assert!(trail.knows_rest());
        assert_eq!(trail.end(), 100_000.0);
        trail.follow(false);
        assert!(!trail.knows_rest());
        trail.reached_end(80_000);
        assert_eq!(trail.end(), 80_000.0);
        trail.land(8_000_000, 70_000);
        assert!(!trail.knows_rest(), "Another guess");
    }

    #[test]
    fn an_end_that_playback_passes_moves_on() {
        let mut trail = trail();
        let end = trail.end() as u64;
        trail.pass(at(end + 500, 9 * MIB));
        assert!(trail.estimate_from(at(end + 500, 9 * MIB), 40.0));
        assert!(trail.end() > (end + 500) as f64);
        assert!(!trail.estimate_from(at(end + 501, 9 * MIB + 100), 40.0));
        assert!(trail.byte(end + 600) < 10.0 * MIB as f64);
    }
}
