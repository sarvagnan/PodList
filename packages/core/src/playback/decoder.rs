//! Symphonia audio decoder feeding `podlist-audio` pause trimming and DSP, then
//! WSOLA speed scaling.

use super::gain_map::{FileGain, GainMap};
use super::stream::AudioInput;
use super::time_scale::WsolaTimeScaler;
use super::timeline::{SourceSpan, Timeline};
use crate::domain::types::{EnhanceSpeech, ResolvedAudioSettings, TrimSilence};
use podlist_audio::{PauseTrimmer, Run};
use std::fmt;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{CODEC_TYPE_NULL, Decoder, DecoderOptions};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::{Time, TimeBase};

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

pub struct AudioDecoder {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn Decoder>,
    track_id: u32,
    time_base: TimeBase,
    source_rate: u32,
    output_rate: u32,
    is_local: bool,
    duration_seconds: Option<f64>,
    position_seconds: f64,
    dsp: Option<podlist_audio::StreamProcessor>,
    dsp_effects: podlist_audio::Effects,
    /// The volume planned for this download, if the audio is one.
    gain: Option<FileGain>,
    trim: TrimSilence,
    trimmer: PauseTrimmer,
    scaler: WsolaTimeScaler,
    /// Decoded frames the trimmer has not kept or removed yet.
    undecided: Timeline,
    /// The newest processed audio, kept from the scaler so that it can shape
    /// the end of the file.
    reserve: Vec<f32>,
    /// Output-rate frames in the scaler and `reserve` that no output played yet.
    scaling: Timeline,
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
        let is_local = input.is_local();
        let mut hint = Hint::new();
        if let Some(ext) = input.hint() {
            hint.with_extension(ext);
        }
        let gain = FileGain::of(&input);
        let media = input.open()?;
        let mut gain = gain.filter(FileGain::is_current);
        let mss = MediaSourceStream::new(media, Default::default());
        let probed = symphonia::default::get_probe().format(
            &hint,
            mss,
            &FormatOptions {
                enable_gapless: true,
                ..Default::default()
            },
            &MetadataOptions::default(),
        )?;

        let format = probed.format;
        let track = format
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .ok_or(DecoderError::NoAudioTrack)?;

        let track_id = track.id;
        let source_rate = track.codec_params.sample_rate.unwrap_or(44_100);
        let time_base = track
            .codec_params
            .time_base
            .unwrap_or_else(|| TimeBase::new(1, source_rate));
        let duration_seconds = track.codec_params.n_frames.map(|frames| {
            let t = time_base.calc_time(frames);
            t.seconds as f64 + t.frac
        });

        let decoder = symphonia::default::get_codecs()
            .make(&track.codec_params, &DecoderOptions::default())?;

        let dsp = podlist_audio::StreamProcessor::new(output_rate as usize, 2);
        let dsp_effects = to_dsp_effects(settings);
        if let Some(gain) = gain.as_mut().filter(|_| dsp_effects.normalize) {
            gain.want();
        }
        let scaler = WsolaTimeScaler::new(output_rate, speed);

        Ok(Self {
            format,
            decoder,
            track_id,
            time_base,
            source_rate,
            output_rate,
            is_local,
            duration_seconds,
            position_seconds: 0.0,
            dsp,
            dsp_effects,
            gain,
            trim: settings.trim_silence,
            trimmer: PauseTrimmer::new(source_rate as usize, 2),
            scaler,
            undecided: Timeline::default(),
            reserve: Vec::new(),
            scaling: Timeline::default(),
            spans: Vec::new(),
            resample_phase: 0.0,
            last_frame: [0.0, 0.0],
            finished: false,
        })
    }

    pub fn duration_seconds(&self) -> Option<f64> {
        self.duration_seconds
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

    /// Seek to `seconds`. Uses `SeekMode::Accurate` for local/downloaded files
    /// (exact VBR & chapter seeking) and `SeekMode::Coarse` for live HTTP streams.
    pub fn seek(&mut self, seconds: f64) -> Result<f64, DecoderError> {
        let clamped = seconds.max(0.0);
        let secs = clamped.floor() as u64;
        let frac = clamped - secs as f64;
        let mode = if self.is_local {
            SeekMode::Accurate
        } else {
            SeekMode::Coarse
        };
        let seeked = self.format.seek(
            mode,
            SeekTo::Time {
                time: Time::new(secs, frac),
                track_id: Some(self.track_id),
            },
        )?;

        self.decoder.reset();
        self.scaler.reset();
        if let Some(dsp) = self.dsp.as_mut() {
            dsp.reset();
        }
        self.resample_phase = 0.0;
        self.last_frame = [0.0, 0.0];
        self.finished = false;
        let t = self.time_base.calc_time(seeked.actual_ts);
        self.position_seconds = t.seconds as f64 + t.frac;
        self.trimmer.reset();
        self.undecided.reset(self.position_seconds);
        self.reserve.clear();
        self.scaling.reset(self.position_seconds);
        self.spans.clear();
        Ok(self.position_seconds)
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
            let packet = match self.format.next_packet() {
                Ok(p) => p,
                Err(SymphoniaError::IoError(err))
                    if err.kind() == std::io::ErrorKind::UnexpectedEof =>
                {
                    self.finished = true;
                    self.finish(out);
                    return Ok(out.len() > before);
                }
                Err(SymphoniaError::ResetRequired) => {
                    self.decoder.reset();
                    continue;
                }
                Err(err) => return Err(err.into()),
            };

            if packet.track_id() != self.track_id {
                continue;
            }

            let t = self.time_base.calc_time(packet.ts());
            self.position_seconds = t.seconds as f64 + t.frac;

            let decoded = match self.decoder.decode(&packet) {
                Ok(buf) => buf,
                Err(SymphoniaError::DecodeError(_)) => continue,
                Err(err) => return Err(err.into()),
            };

            let spec = *decoded.spec();
            let channels = spec.channels.count().max(1);
            let mut sample_buf = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
            sample_buf.copy_interleaved_ref(decoded);
            let raw = sample_buf.samples();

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

            let rate = spec.rate.max(1);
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
        let before = out.len();
        self.reserve.append(&mut processed);
        let reserved = self.scaler.reserve_frames() * 2;
        let ready = self.reserve.len().saturating_sub(reserved);
        self.scaler.process(&self.reserve[..ready], out);
        self.reserve.drain(..ready);

        let frames = ((out.len() - before) / 2) as f64;
        // The clock never passes the audio that the scaler was given.
        let given = self.scaling.frames() - (self.reserve.len() / 2) as f64;
        let speed = self.scaler.speed();
        let consumed = if (speed - 1.0).abs() < 1e-3 {
            given
        } else {
            // The scaler keeps less than 50 ms of input between calls, so the
            // clock cannot drift however it rounds its steps.
            (frames * speed)
                .max(given - self.output_rate as f64 * 0.05)
                .min(given)
        };
        self.record_output(frames, consumed);
    }

    /// `frames` of output played `consumed` frames of the scaler's input.
    fn record_output(&mut self, frames: f64, consumed: f64) {
        if frames <= 0.0 {
            return;
        }
        if consumed <= 0.0 {
            let at = self.scaling.position();
            self.spans.push(SourceSpan {
                frames,
                start: at,
                end: at,
            });
            return;
        }
        let stretch = frames / consumed;
        self.scaling.take(consumed, |span| {
            self.spans.push(SourceSpan {
                frames: span.frames * stretch,
                ..span
            });
        });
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
        let before = out.len();
        self.scaler.finish(&self.reserve, out);
        self.reserve.clear();
        let frames = ((out.len() - before) / 2) as f64;
        self.record_output(frames, self.scaling.frames());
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
