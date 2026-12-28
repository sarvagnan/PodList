//! Symphonia audio decoder feeding `podlist-audio` pause trimming and DSP, then
//! WSOLA speed scaling.

use super::demux::{Clock, Demuxer};
use super::gain_map::{FileGain, GainMap};
use super::speech::SpeechOnsets;
use super::stream::AudioInput;
use super::time_scale::WsolaTimeScaler;
use super::timeline::{SourceSpan, Timeline};
use crate::domain::types::{EnhanceSpeech, ResolvedAudioSettings, TrimSilence};
use podlist_audio::{PauseTrimmer, Run};
use std::fmt;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{Decoder, DecoderOptions};
use symphonia::core::errors::Error as SymphoniaError;

/// A seek this close to the end of the audio plays nothing and is at the end.
const AT_END: f64 = 0.03;

#[derive(Debug)]
pub enum DecoderError {
    Io(std::io::Error),
    Symphonia(SymphoniaError),
    NoAudioTrack,
}

impl fmt::Display for DecoderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "Audio I/O error: {e}"),
            Self::Symphonia(m) => write!(f, "Audio decode error: {m}"),
            Self::NoAudioTrack => f.write_str("No supported audio track found"),
        }
    }
}

impl std::error::Error for DecoderError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::Symphonia(error) => Some(error),
            Self::NoAudioTrack => None,
        }
    }
}

impl From<SymphoniaError> for DecoderError {
    fn from(error: SymphoniaError) -> Self {
        match error {
            SymphoniaError::IoError(error) => Self::Io(error),
            other => Self::Symphonia(other),
        }
    }
}

impl DecoderError {
    pub(super) fn audio_changed(&self) -> bool {
        matches!(self, Self::Io(error) if super::stream::is_changed(error))
    }

    pub(super) fn seek_refused(&self) -> bool {
        match self {
            Self::Io(error) => error.kind() == std::io::ErrorKind::UnexpectedEof,
            Self::Symphonia(SymphoniaError::SeekError(_) | SymphoniaError::DecodeError(_)) => true,
            _ => false,
        }
    }
}

impl From<std::io::Error> for DecoderError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

/// Decoded audio, interleaved stereo at the source's rate.
struct Decoded {
    stereo: Vec<f32>,
    rate: u32,
    /// Source time of its first frame.
    start: f64,
}

pub struct AudioDecoder {
    demuxer: Demuxer,
    decoder: Box<dyn Decoder>,
    /// What a seek decoded from where it landed on.
    landed: Option<Decoded>,
    source_rate: u32,
    output_rate: u32,
    position_seconds: f64,
    dsp: Option<podlist_audio::StreamProcessor>,
    dsp_effects: podlist_audio::Effects,
    /// The volume planned for this download, if the audio is one.
    gain: Option<FileGain>,
    trim: TrimSilence,
    trimmer: PauseTrimmer,
    speech: SpeechOnsets,
    scaler: WsolaTimeScaler,
    /// Decoded frames the trimmer has not kept or removed yet.
    undecided: Timeline,
    /// The newest processed audio, kept from the scaler so that it can shape
    /// the end of the file.
    reserve: Vec<f32>,
    /// Output-rate frames in the scaler and `reserve` that no output played yet.
    scaling: Timeline,
    /// Kept output-rate frames reached by the last scaler mark since seek.
    scaled_through: f64,
    spans: Vec<SourceSpan>,
    resample_phase: f64,
    last_frame: [f32; 2],
    finished: bool,
}

impl AudioDecoder {
    pub fn open(
        input: AudioInput,
        output_rate: u32,
        speed: f64,
        settings: &ResolvedAudioSettings,
    ) -> Result<Self, DecoderError> {
        let gain = FileGain::of(&input);
        let demuxer = Demuxer::open(input)?;
        let mut gain = gain.filter(FileGain::is_current);
        let source_rate = demuxer.params.sample_rate.unwrap_or(44_100);
        let decoder =
            symphonia::default::get_codecs().make(&demuxer.params, &DecoderOptions::default())?;

        let dsp = podlist_audio::StreamProcessor::new(output_rate as usize, 2);
        let dsp_effects = to_dsp_effects(settings);
        if let Some(gain) = gain.as_mut().filter(|_| dsp_effects.normalize) {
            gain.want();
        }
        let mut scaler = WsolaTimeScaler::new(output_rate, speed);
        scaler.set_experimental_hybrid(
            std::env::var_os("PODLIST_EXPERIMENTAL_HYBRID_SPEECH").is_some_and(|s| s == "1"),
        );

        Ok(Self {
            demuxer,
            decoder,
            landed: None,
            source_rate,
            output_rate,
            position_seconds: 0.0,
            dsp,
            dsp_effects,
            gain,
            trim: settings.trim_silence,
            trimmer: PauseTrimmer::new(source_rate as usize, 2),
            speech: SpeechOnsets::default(),
            scaler,
            undecided: Timeline::default(),
            reserve: Vec::new(),
            scaling: Timeline::default(),
            scaled_through: 0.,
            spans: Vec::new(),
            resample_phase: 0.0,
            last_frame: [0.0, 0.0],
            finished: false,
        })
    }

    /// A guess when [`Self::duration_is_approximate`].
    pub fn duration_seconds(&self) -> Option<f64> {
        self.demuxer.clock().duration
    }

    /// Not all of the audio was counted, and the file doesn't say how much there is.
    pub fn duration_is_approximate(&self) -> bool {
        self.demuxer.clock().approximate.duration
    }

    /// The last seek went to where the audio should be, by what is known of a file that
    /// doesn't say. Positions from there on are as far off as that was.
    pub fn position_is_approximate(&self) -> bool {
        self.demuxer.clock().approximate.position
    }

    /// The duration less the position isn't exactly what is left.
    pub fn remaining_is_approximate(&self) -> bool {
        self.demuxer.clock().approximate.remaining
    }

    pub(super) fn clock(&self) -> Clock {
        self.demuxer.clock()
    }

    /// Find out how much is left where that costs no request. True when [`Self::clock`]
    /// is another now.
    pub fn learn_duration(&mut self) -> bool {
        self.demuxer.learn()
    }

    /// Start of the last packet read, or where the last seek landed. Trimming
    /// and speed hold audio back, so use [`Self::source_spans`] for what the
    /// output plays.
    pub fn position_seconds(&self) -> f64 {
        self.position_seconds
    }

    /// The source time of the audio appended by the last
    /// [`Self::decode_next_into`], in order. Removed pauses are gaps.
    pub fn source_spans(&self) -> &[SourceSpan] {
        &self.spans
    }

    /// Where speech began in the audio decoded since the last call.
    pub(super) fn take_speech(&mut self) -> Vec<f64> {
        self.speech.take()
    }

    pub fn is_finished(&self) -> bool {
        self.finished
    }

    pub fn set_speed(&mut self, speed: f64) {
        self.scaler.set_speed(speed);
    }

    pub fn set_audio_settings(&mut self, settings: &ResolvedAudioSettings) {
        self.dsp_effects = to_dsp_effects(settings);
        if let Some(gain) = self.gain.as_mut().filter(|_| self.dsp_effects.normalize) {
            gain.want();
        }
        self.trim = settings.trim_silence;
    }

    /// Seek to `seconds`, to the frame if the file says where its frames are. Compressed
    /// audio needs what came before it, so that is decoded too and dropped. Says where
    /// the next audio is from, which can be a guess ([`Self::position_is_approximate`]).
    pub fn seek(&mut self, seconds: f64) -> Result<f64, DecoderError> {
        let target = seconds.max(0.0);
        self.landed = None;
        let target = self.demuxer.seek(target)?;
        self.decoder.reset();
        let mut end = f64::NEG_INFINITY;
        while self.landed.is_none() {
            let Some(mut decoded) = self.decode_packet()? else {
                if target > end + AT_END {
                    return Err(std::io::Error::from(std::io::ErrorKind::UnexpectedEof).into());
                }
                break;
            };
            let (rate, frames) = (f64::from(decoded.rate), decoded.stereo.len() / 2);
            end = decoded.start + frames as f64 / rate;
            let early = ((target - decoded.start) * rate).round().max(0.0) as usize;
            if early < frames {
                decoded.stereo.drain(..early * 2);
                decoded.start += early as f64 / rate;
                self.landed = Some(decoded);
            }
        }

        self.scaler.reset();
        if let Some(dsp) = self.dsp.as_mut() {
            dsp.reset();
        }
        self.resample_phase = 0.0;
        self.last_frame = [0.0, 0.0];
        self.finished = false;
        self.position_seconds = self.landed.as_ref().map_or(end, |landed| landed.start);
        self.trimmer.reset();
        self.speech.reset();
        self.undecided.reset(self.position_seconds);
        self.reserve.clear();
        self.scaling.reset(self.position_seconds);
        self.scaled_through = 0.;
        self.spans.clear();
        Ok(self.position_seconds)
    }

    /// The next packet that can be decoded, or None at the end of the file.
    fn decode_packet(&mut self) -> Result<Option<Decoded>, DecoderError> {
        loop {
            let unit = match self.demuxer.next() {
                Ok(Some(unit)) => unit,
                Ok(None) => return Ok(None),
                Err(SymphoniaError::ResetRequired) => {
                    self.decoder.reset();
                    continue;
                }
                Err(err) => return Err(err.into()),
            };
            let decoded = match self.decoder.decode(&unit.packet) {
                Ok(buf) => buf,
                Err(SymphoniaError::DecodeError(_)) => continue,
                Err(err) => return Err(err.into()),
            };

            let spec = *decoded.spec();
            let channels = spec.channels.count().max(1);
            let mut sample_buf = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
            sample_buf.copy_interleaved_ref(decoded);
            let raw = sample_buf.samples();
            let own = unit.own(raw.len() / channels, spec.rate);
            let raw = &raw[own.start * channels..own.end * channels];

            // Convert to stereo interleaved f32.
            let mut stereo = Vec::with_capacity((raw.len() / channels) * 2);
            if channels == 1 {
                for &s in raw {
                    stereo.push(s);
                    stereo.push(s);
                }
            } else {
                for frame in raw.chunks_exact(channels) {
                    stereo.push(frame[0]);
                    stereo.push(frame[1]);
                }
            }
            return Ok(Some(Decoded {
                stereo,
                rate: spec.rate.max(1),
                start: unit.start,
            }));
        }
    }

    /// Decode the next audible audio into stereo f32 PCM at `output_rate`,
    /// applying Trim Silence, `podlist-audio` DSP and WSOLA pitch-preserving
    /// speed scaling. Returns `Ok(false)` at clean EOF, after the last held
    /// audio.
    pub fn decode_next_into(&mut self, out: &mut Vec<f32>) -> Result<bool, DecoderError> {
        self.spans.clear();
        if self.finished {
            return Ok(false);
        }
        let before = out.len();
        loop {
            let decoded = match self.landed.take() {
                Some(landed) => Some(landed),
                None => self.decode_packet()?,
            };
            let Some(Decoded {
                stereo,
                rate,
                start,
            }) = decoded
            else {
                self.finished = true;
                self.finish(out);
                return Ok(out.len() > before);
            };
            self.position_seconds = start;
            if rate != self.source_rate {
                self.release_held(out);
                self.source_rate = rate;
                self.trimmer = PauseTrimmer::new(rate as usize, 2);
            }
            let frames = (stereo.len() / 2) as f64;
            self.undecided.push(SourceSpan {
                frames,
                start: self.position_seconds,
                end: self.position_seconds + frames / rate as f64,
            });

            // Detect pauses before any gain, filtering or downmix.
            let mut kept = Vec::with_capacity(stereo.len());
            let mut runs = Vec::new();
            self.speech.hear(&stereo, start, rate);
            self.trimmer
                .process(&stereo, trim_strength(self.trim), &mut kept, &mut runs);
            self.render(kept, &runs, out);
            if out.len() > before {
                return Ok(true);
            }
        }
    }

    /// Resample, process and scale the frames the trimmer kept.
    fn render(&mut self, kept: Vec<f32>, runs: &[Run], out: &mut Vec<f32>) {
        let scale = self.output_rate as f64 / self.source_rate as f64;
        let mut sources = Vec::new();
        for run in runs {
            match *run {
                Run::Kept(frames) => self.undecided.take(frames as f64, |span| {
                    let span = SourceSpan {
                        frames: span.frames * scale,
                        ..span
                    };
                    self.scaling.push(span);
                    sources.push(span);
                }),
                Run::Removed(frames) => self.undecided.take(frames as f64, |_| {}),
            }
        }

        let mut processed = if self.source_rate == self.output_rate {
            kept
        } else {
            self.resample_stereo(&kept, self.source_rate, self.output_rate)
        };

        // Apply PodList DSP effects (normalize, speech enhance, mono, boost).
        if let Some(dsp) = self.dsp.as_mut() {
            match self.gain.as_ref().and_then(FileGain::map) {
                Some(map) if self.dsp_effects.normalize => {
                    render_mapped(dsp, map, &sources, &mut processed, self.dsp_effects);
                }
                _ => dsp.render_interleaved(&mut processed, self.dsp_effects),
            }
        }

        // Apply WSOLA pitch-preserving speed scaling to all but the reserve.
        self.reserve.append(&mut processed);
        let reserved = self.scaler.reserve_frames() * 2;
        let ready = self.reserve.len().saturating_sub(reserved);
        self.scaler.process(&self.reserve[..ready], out);
        self.reserve.drain(..ready);

        self.record_output(false);
    }

    /// Follow each join back through the kept audio. A packet may span
    /// several joins, each with its own local speed, and removed pauses.
    fn record_output(&mut self, finishing: bool) {
        let marks = self.scaler.marks();
        let mut done = 0;
        for (i, mark) in marks.iter().enumerate() {
            let frames = (mark.output - done) as f64;
            done = mark.output;
            // Resampling can leave a fractional source frame at EOF.
            let available = self.scaling.frames();
            let consumed = if finishing && i + 1 == marks.len() {
                available
            } else {
                (mark.input as f64 - self.scaled_through)
                    .max(0.)
                    .min(available)
            };
            self.scaled_through += consumed;
            if consumed <= 0. {
                let at = self.scaling.position();
                self.spans.push(SourceSpan {
                    frames,
                    start: at,
                    end: at,
                });
                continue;
            }
            let stretch = frames / consumed;
            self.scaling.take(consumed, |span| {
                self.spans.push(SourceSpan {
                    frames: span.frames * stretch,
                    ..span
                });
            });
        }
    }

    fn release_held(&mut self, out: &mut Vec<f32>) {
        let (mut kept, mut runs) = (Vec::new(), Vec::new());
        self.trimmer.drain(&mut kept, &mut runs);
        if !kept.is_empty() {
            self.render(kept, &runs, out);
        }
    }

    /// Play what the trimmer, reserve and scaler still hold at the end of the
    /// file, so the output ends on its last sample at its last source time.
    fn finish(&mut self, out: &mut Vec<f32>) {
        self.release_held(out);
        self.scaler.finish(&self.reserve, out);
        self.reserve.clear();
        self.record_output(true);
    }

    fn resample_stereo(&mut self, input: &[f32], in_rate: u32, out_rate: u32) -> Vec<f32> {
        let in_frames = input.len() / 2;
        if in_frames == 0 {
            return Vec::new();
        }
        let ratio = in_rate as f64 / out_rate as f64;
        let est = ((in_frames as f64 / ratio) as usize + 4) * 2;
        let mut out = Vec::with_capacity(est);
        let mut pos = self.resample_phase;
        while pos < in_frames as f64 {
            let i0 = pos.floor() as isize;
            let frac = (pos - i0 as f64) as f32;
            let f0 = if i0 < 0 {
                self.last_frame
            } else {
                let u = i0 as usize;
                [input[u * 2], input[u * 2 + 1]]
            };
            let i1 = (i0 + 1).min(in_frames as isize - 1).max(0) as usize;
            let f1 = [input[i1 * 2], input[i1 * 2 + 1]];
            out.push(f0[0] + (f1[0] - f0[0]) * frac);
            out.push(f0[1] + (f1[1] - f0[1]) * frac);
            pos += ratio;
        }
        self.resample_phase = pos - in_frames as f64;
        self.last_frame = [input[(in_frames - 1) * 2], input[(in_frames - 1) * 2 + 1]];
        out
    }
}

/// Process stereo `samples` that play `sources` in order, with the gain that `map`
/// has for their source time.
fn render_mapped(
    dsp: &mut podlist_audio::StreamProcessor,
    map: &GainMap,
    sources: &[SourceSpan],
    samples: &mut [f32],
    effects: podlist_audio::Effects,
) {
    let mut rest = samples;
    let (mut before, mut done) = (0.0, 0);
    for span in sources {
        let pace = span.frames / (span.end - span.start);
        for (from, to) in GainMap::slopes(span.start, span.end) {
            let end = (before + (to - span.start) * pace).round() as usize;
            let frames = end.saturating_sub(done).min(rest.len() / 2);
            let (part, later) = rest.split_at_mut(frames * 2);
            dsp.ramp_gain(map.at(from), map.at(to), frames);
            dsp.render_interleaved(part, effects);
            rest = later;
            done += frames;
        }
        before += span.frames;
    }
    // Resampling can round up to one more frame than the spans have.
    if let Some(last) = sources.last().filter(|_| !rest.is_empty()) {
        let gain = map.at(last.end);
        dsp.ramp_gain(gain, gain, rest.len() / 2);
    }
    dsp.render_interleaved(rest, effects);
}

fn trim_strength(trim: TrimSilence) -> i32 {
    match trim {
        TrimSilence::Off => 0,
        TrimSilence::Gentle => 1,
        TrimSilence::Balanced => 2,
        TrimSilence::Aggressive => 3,
    }
}

fn to_dsp_effects(settings: &ResolvedAudioSettings) -> podlist_audio::Effects {
    podlist_audio::Effects {
        normalize: settings.normalize_volume,
        speech: match settings.enhance_speech {
            EnhanceSpeech::Off => 0,
            EnhanceSpeech::Light => 1,
            EnhanceSpeech::Strong => 2,
        },
        mono: settings.mono_audio,
        boost: settings.volume_boost,
    }
}
