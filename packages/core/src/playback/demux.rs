//! Packets and their source time, from any container and from hosts that only send a
//! file from its start.
//!
//! Symphonia finds the packets. This decides what it may do to get there: which bytes a
//! seek asks for, and what can play while the rest of a file is still on its way.

use super::decoder::DecoderError;
use super::frames::{self, Header, Kind, Run};
use super::priming::{Recording, describes_first};
use super::seek_index::{Index, Key};
use super::seek_table::{Places, Tag};
use super::stream::{Arrival, AudioInput};
use super::trail::{Point, Trail};
use std::collections::VecDeque;
use std::io::{self, ErrorKind, Read, Seek, SeekFrom};
use std::ops::Range;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use symphonia::core::audio::SignalSpec;
use symphonia::core::codecs::{
    CODEC_TYPE_AAC, CODEC_TYPE_MP1, CODEC_TYPE_MP2, CODEC_TYPE_MP3, CODEC_TYPE_NULL,
    CODEC_TYPE_VORBIS, CodecParameters,
};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::{FormatOptions, FormatReader, Packet, SeekMode, SeekTo};
use symphonia::core::io::{MediaSource, MediaSourceStream, ReadBytes};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::{Time, TimeBase};
use symphonia::default::formats::{AdtsReader, MpaReader};

/// What is read to find frames: one piece of a file that is still arriving.
const WINDOW: usize = 16 * 1024;
/// An MP3 frame can use bits from up to 511 bytes before it, not counting headers.
const RESERVOIR: f64 = 1024.0;
/// What a host is asked for at once. Reading less of it saves nothing.
const PIECE: u64 = 64 * 1024;
/// How much less than its frames say the average of a constant bitrate can be.
const STEADY: f64 = 0.01;
/// A file this much shorter than it says was cut.
const CUT: f64 = 0.5;
/// Where a seek past a guessed end goes: so many seconds before it. The audio may well be
/// longer than the guess, and only its real end may end it.
const BEFORE_END: f64 = 30.0;
/// A position this many times past a guessed end is from another file.
const ANOTHER_FILE: f64 = 1.5;
/// The end of a stream is counted when no more than this is left and all of it is here.
const REST: u64 = 4 * 1024 * 1024;

struct Reader {
    media: Box<dyn MediaSource>,
    position: u64,
    index: Option<Index>,
}

impl Read for Reader {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        let n = self.media.read(bytes)?;
        if let Some(index) = &mut self.index {
            index.observe(self.position, &bytes[..n]);
        }
        self.position += n as u64;
        Ok(n)
    }
}

impl Seek for Reader {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.position = self.media.seek(to)?;
        Ok(self.position)
    }
}

/// The bytes, for as many readers after each other as it takes.
#[derive(Clone)]
struct Source {
    media: Arc<Mutex<Reader>>,
    /// Without this Symphonia reads on from where it is, and never looks at the end.
    seekable: Arc<AtomicBool>,
}

impl Source {
    fn media(&self) -> MutexGuard<'_, Reader> {
        self.media.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn set_seekable(&self, seekable: bool) {
        self.seekable.store(seekable, Ordering::Relaxed);
    }

    /// Up to `limit` bytes from `at`, fewer only at the end of the file.
    fn window(&self, at: u64, limit: usize) -> io::Result<Vec<u8>> {
        let mut media = self.media();
        media.seek(SeekFrom::Start(at))?;
        let mut out = Vec::new();
        media.by_ref().take(limit as u64).read_to_end(&mut out)?;
        Ok(out)
    }

    fn from(&self, at: u64) -> io::Result<MediaSourceStream> {
        let media = Box::new(self.clone());
        let mut stream = MediaSourceStream::new(media, Default::default());
        stream.seek(SeekFrom::Start(at))?;
        Ok(stream)
    }
}

impl Read for Source {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.media().read(buf)
    }
}

impl Seek for Source {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        self.media().seek(pos)
    }
}

impl MediaSource for Source {
    fn is_seekable(&self) -> bool {
        self.seekable.load(Ordering::Relaxed)
    }

    fn byte_len(&self) -> Option<u64> {
        self.media().media.byte_len()
    }
}

/// Follow the frames from `from`, which is counted from the one at byte `first`, until
/// frame `until`. Stops before anything that `may_read` doesn't want. The other result is
/// whether it stopped because the file ended.
fn count(
    source: &Source,
    like: &Header,
    first: u64,
    from: Point,
    until: u64,
    mut may_read: impl FnMut(Range<u64>) -> bool,
    mut pass: impl FnMut(Point),
) -> io::Result<(Point, bool)> {
    /// Enough for a header and the name of a tag.
    const LEAST: usize = 48;
    let (mut now, mut at) = (from, first + from.byte);
    let (mut window, mut start, mut last) = (Vec::new(), at, false);
    while now.frame < until {
        let mut skip = (at - start) as usize;
        if skip + LEAST > window.len() && !last {
            let piece = (at / PIECE + 1) * PIECE;
            let more = piece - at < LEAST as u64;
            let end = piece + if more { PIECE } else { 0 };
            if !may_read(at..end) {
                return Ok((now, false));
            }
            window = source.window(at, (end - at) as usize)?;
            last = (window.len() as u64) < end - at;
            (start, skip) = (at, 0);
        }
        let Some(bytes) = window.get(skip..).filter(|bytes| bytes.len() >= 6) else {
            return Ok((now, true));
        };
        match Header::parse(bytes).filter(|header| header.belongs_with(like)) {
            Some(header) => {
                at += header.length as u64;
                if source.byte_len().is_some_and(|length| at > length) {
                    return Ok((now, true));
                }
                // The reader leaves those out wherever they are.
                let is_tag = header.kind == Kind::Mpeg
                    && Tag::parse(&bytes[..bytes.len().min(LEAST)]).is_some();
                now = Point {
                    frame: now.frame + u64::from(!is_tag),
                    byte: at - first,
                };
                pass(now);
            }
            None => {
                let found = frames::find(bytes, Some(like)).map(|(skip, _)| skip);
                at += found.unwrap_or(bytes.len().saturating_sub(5)).max(1) as u64;
            }
        }
    }
    Ok((now, false))
}

/// What a source knows about its times.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct Clock {
    pub duration: Option<f64>,
    pub approximate: Approximate,
}

/// What is a guess, because the file doesn't say and not all of it was counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Approximate {
    pub position: bool,
    pub duration: bool,
    /// How much is left. That can be exact between two guesses.
    pub remaining: bool,
}

#[derive(Debug, PartialEq)]
enum Shape {
    /// Frames from this byte on, and nothing that says where each one is.
    Bare(u64, Header),
    Mp4,
    Other,
}

fn shape(source: &Source) -> io::Result<Shape> {
    let mut at = 0;
    loop {
        let start = source.window(at, 12)?;
        match start.as_slice() {
            [b'I', b'D', b'3', _, _, flags, size @ ..] if size.len() >= 4 => {
                let size = size[..4]
                    .iter()
                    .fold(0, |size, &b| size << 7 | u64::from(b & 127));
                let footer = u64::from(flags >> 4 & 1) * 10;
                at += 10 + size + footer;
            }
            [_, _, _, _, b'f', b't', b'y', b'p', ..] => return Ok(Shape::Mp4),
            [b'O', b'g', b'g', b'S', ..]
            | [b'R', b'I', b'F', b'F', ..]
            | [b'f', b'L', b'a', b'C', ..] => return Ok(Shape::Other),
            _ => {
                let window = source.window(at, WINDOW)?;
                let found = frames::find(&window, None);
                return Ok(found.map_or(Shape::Other, |(skip, header)| {
                    Shape::Bare(at + skip as u64, header)
                }));
            }
        }
    }
}

/// How the frames of a [`Shape::Bare`] file lie in it.
struct Layout {
    header: Header,
    /// The first byte of the first frame that plays.
    first: u64,
    places: Places,
    /// How many frames before a target the decoder starts, when they are counted.
    lead: u64,
    /// Samples that the encoder put before the audio.
    delay: u64,
    /// What frame the reader started at.
    base: u64,
    /// Count frames from the start, because that costs nothing here or because the host
    /// has to send them all anyway. Otherwise a seek goes by `places`.
    count: bool,
    /// What was counted, where `places` can be wrong and a host has the file.
    trail: Option<Trail>,
    /// The last packet ended here.
    now: Point,
    /// Counting the end of the file came to nothing since the last seek.
    tried: bool,
    /// Only its start was seen, which has one bitrate. Audio starts without waiting for
    /// more, so the first guess looks at the rest.
    unseen: bool,
}

/// A packet, and which part of what it decodes to is the file's.
pub(super) struct Unit {
    pub packet: Packet,
    /// In seconds, after `skip`.
    pub start: f64,
    /// Seconds to leave out at its start.
    pub skip: f64,
    /// Seconds from its start to where the file's audio ends, if that is in it.
    pub end: Option<f64>,
}

impl Unit {
    /// Which of the `frames` that it decoded to are the file's.
    fn own(&self, frames: usize, rate: u32) -> Range<usize> {
        let place = |seconds: f64| ((seconds * f64::from(rate)).round() as usize).min(frames);
        let start = place(self.skip);
        start..self.end.map_or(frames, place).max(start)
    }

    /// Playback and gain analysis use the same trimmed stereo frames.
    pub fn stereo(
        &self,
        samples: &[f32],
        spec: SignalSpec,
    ) -> impl ExactSizeIterator<Item = [f32; 2]> {
        let packet = samples.chunks_exact(spec.channels.count().max(1));
        let own = self.own(packet.len(), spec.rate);
        packet
            .take(own.end)
            .skip(own.start)
            .map(|frame| match *frame {
                [left, right, ..] => [left, right],
                [one] => [one; 2],
                [] => [0.0; 2],
            })
    }
}

pub(super) struct Demuxer {
    source: Source,
    arrival: Option<Arrival>,
    is_local: bool,
    format: Box<dyn FormatReader>,
    pub track_id: u32,
    pub params: CodecParameters,
    time_base: TimeBase,
    layout: Option<Layout>,
    /// Only reads on. To go back, the file is opened again from its start.
    forward_only: bool,
    /// Samples in the file, when it says so itself.
    declared: Option<u64>,
    /// `params` only has a guess at that.
    unsure_length: bool,
    /// What to play of an MP4.
    recording: Recording,
    /// Where the encoder's padding starts, and how long it is.
    padding: Option<(u64, u64)>,
    added_after: u64,
    /// Packets with padding, or past the end that the file declared.
    held: Vec<Unit>,
    ready: VecDeque<Unit>,
    /// Source time that the reader got to.
    reached: f64,
    /// Where the last packet ended by its own count, while reading on without the end.
    counted: Option<u64>,
    /// By how much the last page of an Ogg file is longer than its audio.
    excess: u64,
}

fn end_of_file() -> SymphoniaError {
    SymphoniaError::IoError(ErrorKind::UnexpectedEof.into())
}

fn is_end(error: &SymphoniaError) -> bool {
    matches!(error, SymphoniaError::IoError(e) if e.kind() == ErrorKind::UnexpectedEof)
}

impl Demuxer {
    pub fn open(input: AudioInput) -> Result<Self, DecoderError> {
        let is_local = input.is_local();
        let (media, arrival, key) = match input {
            AudioInput::LocalFile { path, .. } => {
                let file = std::fs::File::open(&path)?;
                let key = Key::local(&path, &file);
                (Box::new(file) as Box<dyn MediaSource>, None, key)
            }
            input => {
                let (media, arrival) = input.open_watched()?;
                (media, arrival, None)
            }
        };
        let media = Reader {
            media,
            position: 0,
            index: None,
        };
        let source = Source {
            media: Arc::new(Mutex::new(media)),
            seekable: Arc::new(AtomicBool::new(true)),
        };
        let shape = shape(&source)?;
        if let Shape::Bare(at, header) = shape
            && let Some(demuxer) = Self::open_bare(&source, &arrival, is_local, at, header, key)?
        {
            return Ok(demuxer);
        }
        Self::open_container(source, arrival, is_local, shape == Shape::Mp4)
    }

    fn open_container(
        source: Source,
        arrival: Option<Arrival>,
        is_local: bool,
        mp4: bool,
    ) -> Result<Self, DecoderError> {
        // An MP4 that was cut has an index of more than what came, which only reading on accepts.
        let mut forward_only = arrival
            .as_ref()
            .is_some_and(|arrival| arrival.is_arriving() || (mp4 && arrival.may_be_cut()));
        if forward_only && mp4 && !describes_first(&|at, limit| source.window(at, limit))? {
            // It can't be decoded before its last bytes.
            source.media().seek(SeekFrom::End(0))?;
            forward_only = false;
        }
        source.set_seekable(!forward_only);
        let probed = symphonia::default::get_probe().format(
            &Hint::new(),
            source.from(0)?,
            &FormatOptions {
                enable_gapless: true,
                ..Default::default()
            },
            &MetadataOptions::default(),
        );
        if mp4 {
            // It knows where every packet is from here on, and they can be anywhere.
            source.set_seekable(true);
            forward_only = false;
        }
        let mut format = probed?.format;
        let track = format
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .ok_or(DecoderError::NoAudioTrack)?;
        let (track_id, mut params) = (track.id, track.codec_params.clone());
        let rate = params.sample_rate.unwrap_or(44_100);
        let time_base = params.time_base.unwrap_or_else(|| TimeBase::new(1, rate));
        let mut recording = Recording::default();
        if mp4 {
            let length = params.n_frames.filter(|&n| n > 0);
            recording = recording_of(&source, format.as_mut(), track_id, time_base, rate, length)?;
            if let Some(length) = length {
                let end = recording.end.unwrap_or(length);
                params.n_frames = Some(end - recording.start);
            }
        }
        Ok(Self {
            source,
            arrival,
            is_local,
            track_id,
            time_base,
            recording,
            layout: None,
            unsure_length: false,
            forward_only,
            declared: params.n_frames.filter(|&n| n > 0),
            params,
            padding: None,
            added_after: 0,
            held: Vec::new(),
            ready: VecDeque::new(),
            reached: 0.0,
            counted: None,
            excess: 0,
            format,
        })
    }

    /// None when there is no audio after all in what looked like frames.
    fn open_bare(
        source: &Source,
        arrival: &Option<Arrival>,
        is_local: bool,
        at: u64,
        header: Header,
        key: Option<Key>,
    ) -> Result<Option<Self>, DecoderError> {
        // Every seek is made here, and without it nothing is guessed from the length.
        source.set_seekable(false);
        let opened = match read_frames(source, header.kind, at) {
            Ok(opened) => opened,
            Err(SymphoniaError::IoError(e)) if e.kind() != ErrorKind::UnexpectedEof => {
                return Err(e.into());
            }
            Err(_) => return Ok(None),
        };
        let Some(track) = opened.tracks().first() else {
            return Ok(None);
        };
        let (track_id, mut params) = (track.id, track.codec_params.clone());
        // Past the frame with the tag, if there is one.
        let first = opened.into_inner().pos();
        let own = first.saturating_sub(at);
        let table = Tag::parse(&source.window(at, own.min(WINDOW as u64) as usize)?)
            .filter(|_| header.kind == Kind::Mpeg);
        let arriving = arrival.as_ref().is_some_and(Arrival::is_arriving);
        let audio = source.byte_len().map(|n| n.saturating_sub(first));
        let prefix = source.window(first, WINDOW)?;
        let run = Run::of(&prefix);
        if let Some(length) = audio
            && let Some(key) = key.or_else(|| arrival.as_ref()?.bind_index())
            && let Some(mut index) = Index::open(key, first, length, header, &prefix)
        {
            index.observe(first, &prefix);
            source.media().index = Some(index);
        }
        let (delay, padding) = match (params.delay, params.padding) {
            (Some(delay), padding) => (u64::from(delay), padding.map(u64::from)),
            _ => (0, None),
        };
        // The tag counts whole frames, so with what the encoder added.
        let added = delay + padding.unwrap_or(0);
        let tag = params.n_frames.filter(|_| header.kind == Kind::Mpeg);
        let tag = tag.map(|samples| samples.saturating_sub(added));
        let average = table.as_ref().and_then(|table| table.average(own, audio));
        let average = average.filter(|&average| average >= 1.0);
        let constant = table.as_ref().is_some_and(|table| !table.variable);
        let tagged = table.is_some();
        let steady = run.steady.filter(|steady| match (&table, average) {
            // The first frames can be alike in any file.
            (Some(table), Some(average)) => {
                let most = if table.variable {
                    STEADY / 10.0
                } else {
                    STEADY
                };
                (steady / average - 1.0).abs() < most
            }
            _ => true,
        });
        let whole = audio.filter(|_| !arriving);
        let places = match (steady, average) {
            (Some(steady), _) => Places::even(steady),
            (None, Some(average)) => table
                .and_then(|table| table.places(own, audio))
                .unwrap_or_else(|| Places::even(average)),
            (None, None) => {
                let (stretches, _) = sample(source, first, whole, &header)?;
                if stretches.is_empty() {
                    return Ok(None);
                }
                Places::stretches(&stretches)
            }
        };
        let lead = match header.kind {
            Kind::Mpeg => {
                // Without a tag the rest can still have another bitrate.
                let least = steady.filter(|_| tagged);
                (RESERVOIR / least.unwrap_or(header.least)).ceil() as u64 + 2
            }
            Kind::Adts => 2,
        };
        params.n_frames = tag.or_else(|| {
            audio.map(|audio| places.frame(audio as f64).round() as u64 * header.samples)
        });
        let mut unsure_length = tag.is_none();
        if is_local
            && unsure_length
            && let Some(samples) = source.media().index.as_ref().and_then(Index::duration)
        {
            params.n_frames = Some(samples);
            unsure_length = false;
        }
        if is_local && unsure_length {
            let (end, _) = count(
                source,
                &header,
                first,
                Point::default(),
                u64::MAX,
                |_| true,
                |_| {},
            )?;
            params.n_frames = Some(end.frame * header.samples);
            unsure_length = false;
        }
        let trail = match audio.filter(|_| !is_local && !arriving) {
            Some(audio) if !(constant && steady.is_some()) => {
                Some(Trail::new(places.clone(), audio))
            }
            _ => None,
        };
        Ok(Some(Self {
            format: read_frames(source, header.kind, first)?,
            source: source.clone(),
            arrival: arrival.clone(),
            is_local,
            track_id,
            time_base: TimeBase::new(1, header.rate),
            layout: Some(Layout {
                header,
                first,
                places,
                lead,
                delay,
                base: 0,
                count: is_local || arriving,
                trail,
                now: Point::default(),
                tried: false,
                unseen: steady.is_some() && !tagged,
            }),
            unsure_length,
            forward_only: true,
            declared: tag,
            recording: Recording::default(),
            padding: tag.zip(padding),
            added_after: padding.unwrap_or(0),
            params,
            held: Vec::new(),
            ready: VecDeque::new(),
            reached: 0.0,
            counted: None,
            excess: 0,
        }))
    }

    pub fn duration_seconds(&self) -> Option<f64> {
        self.params.n_frames.map(|n| self.seconds(n))
    }

    pub fn clock(&self) -> Clock {
        let mut clock = Clock {
            duration: self.duration_seconds(),
            approximate: Approximate {
                duration: self.unsure_length,
                remaining: self.unsure_length,
                position: false,
            },
        };
        if let Some(trail) = self.layout.as_ref().and_then(|l| l.trail.as_ref()) {
            let guess = trail.on_guess();
            let rest = trail.knows_rest();
            clock.approximate = Approximate {
                position: guess,
                duration: self.unsure_length || guess && rest,
                remaining: !rest && (guess || self.unsure_length),
            };
            if self.unsure_length || guess && rest {
                clock.duration = Some(self.after(trail.end()));
            }
        }
        clock
    }

    /// The time at the end of so many frames, without what the encoder added.
    fn after(&self, frames: f64) -> f64 {
        let Some(layout) = &self.layout else {
            return 0.0;
        };
        let added = layout.delay + self.added_after;
        let samples = frames * layout.header.samples as f64 - added as f64;
        samples.max(0.0) / f64::from(layout.header.rate)
    }

    /// Find out more about how much is left, without waiting for a host. True when
    /// [`Self::clock`] says something else now.
    pub fn learn(&mut self) -> bool {
        let Some(layout) = self.layout.as_mut() else {
            return false;
        };
        let Some(arrival) = self.arrival.as_ref().filter(|_| !layout.tried) else {
            return false;
        };
        let (first, header) = (layout.first, layout.header);
        let from = match &layout.trail {
            Some(trail) if trail.knows_rest() || (!self.unsure_length && !trail.on_guess()) => {
                return false;
            }
            Some(trail) => {
                let left = trail.length().saturating_sub(layout.now.byte);
                let here = first + layout.now.byte..first + trail.length();
                (left <= REST && arrival.holds(here)).then_some(layout.now)
            }
            // It is in memory once it is all there.
            None => {
                let whole = self.unsure_length && !arrival.is_arriving();
                (whole && !arrival.may_be_cut()).then(Point::default)
            }
        };
        let Some(from) = from else {
            let second = f64::from(header.rate) / header.samples as f64;
            let now = layout.now;
            let trail = layout.trail.as_mut().filter(|_| self.unsure_length);
            return trail.is_some_and(|trail| trail.estimate_from(now, second));
        };
        layout.tried = true;
        // The reader goes on from where it is.
        let Ok(place) = self.source.media().stream_position() else {
            return false;
        };
        let end = is_frame(&self.source, &header, first + from.byte).and_then(|sure| {
            if !sure {
                return Ok(None);
            }
            let all = |_| true;
            let end = count(&self.source, &header, first, from, u64::MAX, all, |_| {})?;
            Ok(end.1.then_some(end.0.frame))
        });
        let back = self.source.media().seek(SeekFrom::Start(place));
        let (Ok(Some(end)), Ok(_)) = (end, back) else {
            return false;
        };
        if let Some(trail) = layout.trail.as_mut() {
            trail.reached_end(end);
            if trail.on_guess() {
                return true;
            }
        }
        self.params.n_frames = Some(end * header.samples);
        self.unsure_length = false;
        true
    }

    fn seconds(&self, ts: u64) -> f64 {
        in_seconds(self.time_base, ts)
    }

    /// The next packet of the track, or None at the end of the file.
    pub fn next(&mut self) -> Result<Option<Unit>, SymphoniaError> {
        loop {
            if let Some(unit) = self.ready.pop_front() {
                return Ok(Some(unit));
            }
            let packet = match self.format.next_packet() {
                Ok(packet) if packet.track_id() == self.track_id => packet,
                Ok(_) => continue,
                Err(error) if is_end(&error) => {
                    if !self.held.is_empty() {
                        for unit in self.held.iter_mut().rev() {
                            let dur = unit.packet.dur();
                            let cut = self.excess.min(dur);
                            if cut > 0 {
                                unit.end = Some(in_seconds(self.time_base, dur - cut));
                            }
                            self.excess -= cut;
                        }
                        self.ready.extend(self.held.drain(..));
                        continue;
                    }
                    self.check_end()?;
                    return Ok(None);
                }
                Err(error) => return Err(error),
            };
            let Some(layout) = &mut self.layout else {
                let mut ts = packet.ts();
                if self.forward_only {
                    // An Ogg page has the time of its end. The last one has padding after
                    // that, so its packets seem to begin before the page before it ended.
                    let before = self.counted.replace(ts + packet.dur());
                    self.excess += before.map_or(0, |before| before.saturating_sub(ts));
                    ts += self.excess;
                }
                let Recording { start, end } = self.recording;
                if end.is_some_and(|end| ts >= end) {
                    self.check_end()?;
                    return Ok(None);
                }
                let after = ts + packet.dur();
                let skip = start.saturating_sub(ts).min(packet.dur());
                self.reached = self.seconds(after.saturating_sub(start));
                self.held.push(Unit {
                    start: self.seconds((ts + skip).saturating_sub(start)),
                    skip: self.seconds(skip),
                    end: end.map(|end| self.seconds(end - ts)),
                    packet,
                });
                // Keep what may turn out to be that padding.
                let mut after: u64 = self.held.iter().map(|unit| unit.packet.dur()).sum();
                let sure = self.held.iter().take_while(|unit| {
                    after -= unit.packet.dur();
                    after >= self.excess
                });
                let sure = sure.count();
                self.ready.extend(self.held.drain(..sure));
                continue;
            };
            let raw = layout.base * layout.header.samples + packet.ts();
            // Symphonia keeps the header of one kind only.
            let header = if layout.header.kind == Kind::Adts {
                7
            } else {
                0
            };
            layout.now = Point {
                frame: (raw + packet.dur()) / layout.header.samples,
                byte: layout.now.byte + header + packet.buf().len() as u64,
            };
            if let Some(trail) = layout.trail.as_mut() {
                trail.pass(layout.now);
            }
            let skip = layout.delay.saturating_sub(raw).min(packet.dur());
            let start = (raw + skip).saturating_sub(layout.delay);
            let end = (raw + packet.dur()).saturating_sub(layout.delay);
            self.reached = self.seconds(end);
            let mut unit = Unit {
                packet,
                start: self.seconds(start),
                skip: self.seconds(skip),
                end: None,
            };
            match self.padding {
                Some((audio, padding)) if end > audio + padding => {
                    // More follows than there should be, so that wasn't padding.
                    self.padding = None;
                    self.declared = None;
                    for mut held in self.held.drain(..) {
                        held.end = None;
                        self.ready.push_back(held);
                    }
                    self.ready.push_back(unit);
                }
                Some((audio, _)) if end > audio => {
                    let kept = unit.packet.dur().saturating_sub(end - audio);
                    unit.end = Some(self.seconds(kept));
                    self.held.push(unit);
                }
                _ => return Ok(Some(unit)),
            }
        }
    }

    /// A response without a length ends the same way when it was cut. A file that says
    /// how long it is still tells.
    fn check_end(&self) -> io::Result<()> {
        let unsure = self.arrival.as_ref().is_some_and(Arrival::may_be_cut);
        let declared = self.declared.map(|n| self.seconds(n));
        if unsure && declared.is_some_and(|declared| self.reached + CUT < declared) {
            return Err(io::Error::other("Audio host stopped sending early"));
        }
        Ok(())
    }

    /// Go to a packet so far before `seconds` that the decoder is itself again there. Says
    /// where to play from, which is `seconds` unless that is past an end that is a guess.
    pub fn seek(&mut self, seconds: f64) -> Result<f64, DecoderError> {
        self.held.clear();
        self.ready.clear();
        (self.counted, self.excess) = (None, 0);
        let result = if self.layout.is_some() {
            self.seek_frames(seconds)
        } else {
            self.seek_container(seconds).map(|()| seconds)
        };
        if result.is_err() {
            // Wherever it is now, the next seek can't go on from there.
            self.reached = f64::INFINITY;
        }
        result
    }

    fn seek_container(&mut self, seconds: f64) -> Result<(), DecoderError> {
        let rate = f64::from(self.params.sample_rate.unwrap_or(44_100));
        let lead = match self.params.codec {
            CODEC_TYPE_MP1 | CODEC_TYPE_MP2 | CODEC_TYPE_MP3 => 0.5,
            // Two of its longest blocks. Each only sounds right after the one before.
            CODEC_TYPE_VORBIS => 16_384.0 / rate,
            CODEC_TYPE_AAC => 4_096.0 / rate,
            _ => 0.0,
        };
        let to = (seconds + self.seconds(self.recording.start) - lead).max(0.0);
        if self.forward_only {
            let arriving = self.arrival.as_ref().is_some_and(Arrival::is_arriving);
            if !arriving || to < self.reached {
                let source = self.source.clone();
                *self = Self::open_container(source, self.arrival.clone(), self.is_local, false)?;
            }
        }
        let mode = if self.is_local {
            SeekMode::Accurate
        } else {
            SeekMode::Coarse
        };
        let whole = to.floor();
        let time = Time::new(whole as u64, to - whole);
        let track_id = Some(self.track_id);
        let seeked = self.format.seek(mode, SeekTo::Time { time, track_id })?;
        self.reached = self.seconds(seeked.actual_ts);
        Ok(())
    }

    fn seek_frames(&mut self, seconds: f64) -> Result<f64, DecoderError> {
        let reached = self.reached;
        let Some(layout) = self.layout.as_mut() else {
            return Ok(seconds);
        };
        let (samples, kind) = (layout.header.samples, layout.header.kind);
        let target = (seconds * f64::from(layout.header.rate)) as u64 + layout.delay;
        let frame = (target / samples).saturating_sub(layout.lead);
        // A remote prefix is reusable only with a confirmed strong validator.
        // Leave tagged files, unbuffered requests and end recovery alone.
        if self.unsure_length
            && let Some(trail) = &mut layout.trail
            && frame as f64 <= trail.end()
            // A previous guess can cover the same frame. Give a later
            // request a chance to replace it with a verified position.
            && (!trail.covers(frame) || trail.before(frame).1)
            && let Some(arrival) = &self.arrival
            && let Some(index) = self.source.media().index.as_mut()
        {
            arrival.extend_index(index, frame);
            // Even a partial scan replaces the timing estimate for the
            // prefix. Only the remaining bytes are still uncertain.
            if let Some(point) = index.last_anchor().filter(|p| p.frame < frame) {
                trail.note(point, false);
                trail.estimate_from(point, 0.);
            }
        }
        // Keep decoder preroll. Only walk forward from an independently counted
        // anchor, never from the clock of an earlier approximate seek.
        let anchor = self
            .source
            .media()
            .index
            .as_ref()
            .and_then(|i| i.before(frame));
        if let Some(from) = anchor {
            let (now, _) = count(
                &self.source,
                &layout.header,
                layout.first,
                from,
                frame,
                |_| true,
                |_| {},
            )?;
            if now.frame == frame
                && is_frame(&self.source, &layout.header, layout.first + now.byte)?
            {
                self.format = read_frames(&self.source, kind, layout.first + now.byte)?;
                (layout.base, layout.now) = (now.frame, now);
                if let Some(trail) = &mut layout.trail {
                    trail.follow(false);
                    trail.note(now, false);
                }
                layout.tried = false;
                self.reached = seconds;
                return Ok(seconds);
            }
        }
        if layout.trail.is_some() {
            return self.seek_by_trail(seconds, true);
        }
        if layout.count || frame < 2 * layout.lead {
            let at =
                ((reached * f64::from(layout.header.rate)) as u64).saturating_add(layout.delay);
            if layout.base > 0 || frame * samples < at {
                self.format = read_frames(&self.source, kind, layout.first)?;
            }
            if frame > 0 {
                let ts = frame * samples;
                let track_id = self.track_id;
                self.format
                    .seek(SeekMode::Accurate, SeekTo::TimeStamp { ts, track_id })?;
            }
            layout.base = 0;
        } else {
            // Two frames and the reservoir before it, which is less than `lead` frames.
            let from = layout.places.byte((target / samples - 2) as f64) - RESERVOIR;
            let from = layout.first + (from as u64).max(1) - 1;
            let window = self.source.window(from, WINDOW)?;
            let (skip, _) = frames::find(&window, Some(&layout.header)).ok_or_else(end_of_file)?;
            let at = from + skip as u64;
            self.format = read_frames(&self.source, kind, at)?;
            layout.base = layout.places.frame((at - layout.first) as f64).round() as u64;
        }
        self.reached = seconds;
        Ok(seconds)
    }

    /// Count to the target from a frame that was counted before, if what is between them
    /// is here or next to nothing. Otherwise guess where it is.
    fn seek_by_trail(&mut self, seconds: f64, again: bool) -> Result<f64, DecoderError> {
        let Some(layout) = self.layout.as_mut() else {
            return Ok(seconds);
        };
        let Some(trail) = layout.trail.as_mut() else {
            return Ok(seconds);
        };
        let (header, first) = (layout.header, layout.first);
        let target = (seconds * f64::from(header.rate)) as u64 + layout.delay;
        let frame = target / header.samples;
        let start = frame.saturating_sub(layout.lead);
        layout.tried = false;

        let in_seconds = |frames: f64| frames * header.samples as f64 / f64::from(header.rate);
        let end = in_seconds(trail.end());
        // The end itself is a place that a listener can go to.
        if self.unsure_length && !trail.covers(start) && seconds > end + 0.5 {
            if !again || seconds > end * ANOTHER_FILE {
                return Err(end_of_file().into());
            }
            return self.seek_by_trail((end - BEFORE_END).max(0.0), false);
        }

        let arrival = self.arrival.as_ref();
        let holds = |bytes: Range<u64>| arrival.is_some_and(|arrival| arrival.holds(bytes));
        loop {
            let (from, guess) = trail.before(start);
            let away = (trail.byte(start).max(0.0) as u64).saturating_sub(from.byte);
            let here = first + from.byte;
            if !trail.covers(start) && away > PIECE && !holds(here..here + away) {
                break;
            }
            // The reader may have skipped bytes that weren't audio before it got there.
            if from.byte > 0 && !is_frame(&self.source, &header, here)? {
                trail.forget(from, guess);
                continue;
            }
            let mut fetched = 0;
            let may_read = |bytes: Range<u64>| {
                let held = holds(bytes.clone());
                fetched += if held { 0 } else { bytes.end - bytes.start };
                held || fetched <= 2 * PIECE
            };
            let note = |point| trail.note(point, guess);
            let (now, ended) = count(&self.source, &header, first, from, start, may_read, note)?;
            if now.frame == start {
                trail.follow(guess);
                self.format = read_frames(&self.source, header.kind, first + now.byte)?;
                (layout.base, layout.now) = (now.frame, now);
                self.reached = seconds;
                return Ok(seconds);
            }
            if !ended {
                break;
            }
            // It is shorter than it seemed, unless that was known.
            trail.follow(guess);
            trail.reached_end(now.frame);
            if !again || !guess && !self.unsure_length {
                return Err(end_of_file().into());
            }
            if !guess {
                self.params.n_frames = Some(now.frame * header.samples);
                self.unsure_length = false;
            }
            let end = in_seconds(now.frame as f64);
            return self.seek_by_trail((end - BEFORE_END).max(0.0), false);
        }

        if layout.unseen {
            let (stretches, same) = sample(&self.source, first, Some(trail.length()), &header)?;
            if !stretches.is_empty() {
                trail.look(same.map_or_else(|| Places::stretches(&stretches), Places::even));
            }
            layout.unseen = false;
            // That can be before the target now.
            return self.seek_by_trail(seconds, again);
        }

        // Two frames and the reservoir before it, which is less than `lead` frames.
        let lead_frame = frame.saturating_sub(2);
        let mapped = trail.byte(lead_frame);
        let projection = self
            .source
            .media()
            .index
            .as_ref()
            .filter(|_| self.unsure_length && !trail.before(start).1)
            .and_then(|index| index.project(lead_frame, mapped));
        let before = projection.map_or(mapped, |(byte, _)| byte) - RESERVOIR;
        let from = first + (before as u64).max(1) - 1;
        let window = self.source.window(from, WINDOW)?;
        let (skip, _) = frames::find(&window, Some(&header)).ok_or_else(end_of_file)?;
        let at = from + skip as u64;
        self.format = read_frames(&self.source, header.kind, at)?;
        let byte = at - first;
        let latest = frame.saturating_sub(1).max(1);
        layout.now = if let Some((predicted, rate)) = projection {
            // Invert the same rate used to choose the byte, including the
            // reservoir and any bytes skipped to find a complete header.
            let landed = lead_frame as f64 + (byte as f64 - predicted) / rate;
            trail.land_at(byte, (landed.round() as u64).clamp(1, latest))
        } else {
            trail.land(byte, latest)
        };
        layout.base = layout.now.frame;
        self.reached = seconds;
        Ok(seconds)
    }
}

/// Whether a frame like the others starts at this byte, or the file ends there.
fn is_frame(source: &Source, like: &Header, at: u64) -> io::Result<bool> {
    let window = source.window(at, 16)?;
    let header = Header::parse(&window);
    Ok(window.is_empty() || header.is_some_and(|header| header.belongs_with(like)))
}

fn in_seconds(time_base: TimeBase, ts: u64) -> f64 {
    let time = time_base.calc_time(ts);
    time.seconds as f64 + time.frac
}

/// What to play of a track of this length, if that is known.
fn recording_of(
    source: &Source,
    format: &mut dyn FormatReader,
    track: u32,
    time_base: TimeBase,
    rate: u32,
    length: Option<u64>,
) -> io::Result<Recording> {
    let read = |at, limit| source.window(at, limit);
    // The reader goes on from where it is when the audio is in fragments.
    let place = source.media().stream_position()?;
    let edits = Recording::from_edits(&read, track as usize, time_base.denom)?;
    source.media().seek(SeekFrom::Start(place))?;
    if let Some(edits) = edits.filter(|edits| edits.start > 0) {
        return Ok(edits.within(length, false));
    }
    let mut metadata = format.metadata();
    let tags = metadata.skip_to_latest().map(|latest| latest.tags());
    let note = tags
        .into_iter()
        .flatten()
        .find(|tag| tag.key.ends_with(":iTunSMPB"))
        .and_then(|tag| Recording::from_itunes(&tag.value.to_string(), time_base.denom, rate));
    Ok(match (note, edits) {
        (Some(note), _) => note.within(length, true),
        (None, Some(edits)) => edits.within(length, false),
        (None, None) => Recording::default(),
    })
}

/// A part of a file: its length in bytes, and bytes per frame.
type Stretch = (f64, f64);

/// How many bytes a frame has in each part of a file that doesn't say: the parts' lengths
/// in bytes, and bytes per frame. Without a length to go by, only its start. Also the one
/// bitrate that all of them have, if they do.
fn sample(
    source: &Source,
    first: u64,
    audio: Option<u64>,
    header: &Header,
) -> io::Result<(Vec<Stretch>, Option<f64>)> {
    let mut stretches: Vec<Stretch> = Vec::new();
    let mut same: Option<Option<f64>> = None;
    let mut skipped = 0.0;
    // Each place stands for what is nearest to it.
    let shares: &[f64] = if audio.is_some() {
        &[0.125, 0.25, 0.25, 0.375]
    } else {
        &[1.0]
    };
    for (part, share) in shares.iter().enumerate() {
        let length = audio.unwrap_or(1);
        let place = first + length / 4 * part as u64;
        let at = (place / PIECE * PIECE).max(first);
        let whole = audio.map_or(0, |_| PIECE - at % PIECE);
        let window = source.window(at, (whole as usize).max(WINDOW))?;
        let found = frames::find(&window, Some(header));
        let run = found
            .map(|(at, _)| Run::of(&window[at..]))
            .unwrap_or_default();
        let bytes = length as f64 * share + skipped;
        if run.count > 0 {
            let steady = run.steady;
            same = Some(same.map_or(steady, |same| same.filter(|_| same == steady)));
            stretches.push((bytes, run.bytes as f64 / run.count as f64));
            skipped = 0.0;
        } else {
            skipped = bytes;
        }
    }
    if let Some(last) = stretches.last_mut() {
        last.0 += skipped;
    }
    Ok((stretches, same.flatten()))
}

fn read_frames(
    source: &Source,
    kind: Kind,
    at: u64,
) -> Result<Box<dyn FormatReader>, SymphoniaError> {
    let stream = source.from(at)?;
    // The padding is taken off here, because a reader that starts halfway can't.
    let options = FormatOptions {
        enable_gapless: false,
        ..Default::default()
    };
    Ok(match kind {
        Kind::Mpeg => Box::new(MpaReader::try_new(stream, &options)?),
        Kind::Adts => Box::new(AdtsReader::try_new(stream, &options)?),
    })
}

#[cfg(test)]
#[path = "../../tests/audio_fixtures/vbr.rs"]
#[allow(clippy::unwrap_used)]
mod vbr;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod stream_tests;

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::vbr::{DELAY, FRAME, RATE, passages, with_vbri, with_xing};
    use super::*;

    /// Half an hour that starts and ends with music.
    const MUSIC: [(f64, usize); 3] = [(300.0, 160), (1_200.0, 64), (300.0, 160)];
    const SPEECH: [(f64, usize); 1] = [(1_800.0, 64)];

    /// The most seconds that the audio is from the clock after a seek as in a stream, by
    /// what the file says and by its average frame.
    fn away(name: &str, bytes: Vec<u8>, delay: f64) -> (f64, f64) {
        let mut demuxer = Demuxer::open(AudioInput::Memory { bytes, hint: None }).unwrap();
        let audio = demuxer.source.byte_len().unwrap() as f64;
        demuxer.layout.as_mut().unwrap().count = false;
        let own = most_away(name, &mut demuxer, delay);
        let layout = demuxer.layout.as_mut().unwrap();
        layout.places = Places::even(audio / (1_800.0 * RATE / FRAME));
        (
            own,
            most_away(&format!("{name}, average"), &mut demuxer, delay),
        )
    }

    fn most_away(name: &str, demuxer: &mut Demuxer, delay: f64) -> f64 {
        let mut most = 0.0f64;
        let mut sum = 0.0;
        // Without a tag the length is a guess too.
        let audio = demuxer.source.byte_len().unwrap() as f64;
        let guess = demuxer.layout.as_ref().unwrap().places.frame(audio) * FRAME / RATE;
        let part = guess.min(1_800.0) / 30.0;
        for i in 1..30 {
            let target = f64::from(i) * part;
            demuxer.seek(target).unwrap();
            let unit = demuxer.next().unwrap().unwrap();
            // Before the target, with enough for the decoder to start.
            assert!((0.05..1.0).contains(&(target - unit.start)), "{name}");
            let number = unit.packet.buf().last_chunk().unwrap();
            let real = (f64::from(u32::from_be_bytes(*number)) * FRAME - delay) / RATE;
            most = most.max((real - unit.start).abs());
            sum += (real - unit.start).abs();
        }
        println!(
            "{name}: {:.2} s away on average, {most:.2} s at most",
            sum / 29.0
        );
        most
    }

    /// An entry of Xing's table is 1/256 of the file, which is 11 seconds of the speech.
    /// Those of Fraunhofer's are 12 seconds long, with their exact size.
    #[test]
    fn a_seek_goes_by_the_table_of_a_variable_mp3() {
        let audio = passages(&MUSIC);
        let (xing, average) = away("music, Xing", with_xing(&audio), DELAY);
        assert!(xing < 11.0 && average > 10.0 * xing, "{xing}, {average}");
        let (vbri, _) = away("music, VBRI", with_vbri(&audio), 0.0);
        assert!(vbri < 2.0, "{vbri}");
        away("music, no tag", audio, 0.0);
    }

    /// The table must not make it worse where the average is good.
    #[test]
    fn a_seek_in_a_file_that_is_alike_all_through_is_near() {
        let audio = passages(&SPEECH);
        let (xing, average) = away("speech, Xing", with_xing(&audio), DELAY);
        assert!(
            xing < 1_800.0 / 256.0 && xing < average,
            "{xing}, {average}"
        );
        let (vbri, _) = away("speech, VBRI", with_vbri(&audio), 0.0);
        assert!(vbri < 2.0, "{vbri}");
        away("speech, no tag", audio, 0.0);
    }

    /// A tag from before something was put in front of the audio is about other bytes.
    #[test]
    fn a_table_for_another_length_is_not_used() {
        let mut tag = with_xing(&passages(&MUSIC));
        tag.truncate(417);
        let bytes = [tag, passages(&[(1_800.0, 64)])].concat();
        let demuxer = Demuxer::open(AudioInput::Memory { bytes, hint: None }).unwrap();
        let places = &demuxer.layout.unwrap().places;
        assert!((places.frame(2e6) - 2.0 * places.frame(1e6)).abs() < 1e-6);
    }
}
