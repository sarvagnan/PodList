//! Symphonia audio decoder feeding `podlist-audio` DSP + WSOLA speed scaling.

use super::stream::AudioInput;
use super::time_scale::WsolaTimeScaler;
use crate::domain::types::{EnhanceSpeech, ResolvedAudioSettings};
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
    Symphonia(String),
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

impl std::error::Error for DecoderError {}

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
    scaler: WsolaTimeScaler,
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
        let media = input.open()?;
        let mss = MediaSourceStream::new(media, Default::default());
        let probed = symphonia::default::get_probe()
            .format(
                &hint,
                mss,
                &FormatOptions {
                    enable_gapless: true,
                    ..Default::default()
                },
                &MetadataOptions::default(),
            )
            .map_err(|e| DecoderError::Symphonia(e.to_string()))?;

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
            .make(&track.codec_params, &DecoderOptions::default())
            .map_err(|e| DecoderError::Symphonia(e.to_string()))?;

        let dsp = podlist_audio::StreamProcessor::new(output_rate as usize, 2);
        let dsp_effects = to_dsp_effects(settings);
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
            scaler,
            resample_phase: 0.0,
            last_frame: [0.0, 0.0],
            finished: false,
        })
    }

    pub fn duration_seconds(&self) -> Option<f64> {
        self.duration_seconds
    }

    pub fn position_seconds(&self) -> f64 {
        self.position_seconds
    }

    pub fn is_finished(&self) -> bool {
        self.finished
    }

    pub fn set_speed(&mut self, speed: f64) {
        self.scaler.set_speed(speed);
    }

    pub fn set_audio_settings(&mut self, settings: &ResolvedAudioSettings) {
        self.dsp_effects = to_dsp_effects(settings);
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
        let seeked = self
            .format
            .seek(
                mode,
                SeekTo::Time {
                    time: Time::new(secs, frac),
                    track_id: Some(self.track_id),
                },
            )
            .map_err(|e| DecoderError::Symphonia(e.to_string()))?;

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
        Ok(self.position_seconds)
    }

    /// Decode the next packet into stereo f32 PCM at `output_rate`, applying
    /// `podlist-audio` DSP and WSOLA pitch-preserving speed scaling.
    /// Returns `Ok(false)` at clean EOF.
    pub fn decode_next_into(&mut self, out: &mut Vec<f32>) -> Result<bool, DecoderError> {
        if self.finished {
            return Ok(false);
        }
        loop {
            let packet = match self.format.next_packet() {
                Ok(p) => p,
                Err(SymphoniaError::IoError(err))
                    if err.kind() == std::io::ErrorKind::UnexpectedEof =>
                {
                    self.finished = true;
                    return Ok(false);
                }
                Err(SymphoniaError::ResetRequired) => {
                    self.decoder.reset();
                    continue;
                }
                Err(err) => return Err(DecoderError::Symphonia(err.to_string())),
            };

            if packet.track_id() != self.track_id {
                continue;
            }

            let t = self.time_base.calc_time(packet.ts());
            self.position_seconds = t.seconds as f64 + t.frac;

            let decoded = match self.decoder.decode(&packet) {
                Ok(buf) => buf,
                Err(SymphoniaError::DecodeError(_)) => continue,
                Err(err) => return Err(DecoderError::Symphonia(err.to_string())),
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

            // Resample to output_rate if needed.
            let rate = spec.rate.max(1);
            if rate != self.source_rate {
                self.source_rate = rate;
            }
            let resampled = if rate == self.output_rate {
                stereo
            } else {
                self.resample_stereo(&stereo, rate, self.output_rate)
            };

            // Apply PodList DSP effects (normalize, speech enhance, mono, boost).
            let mut processed = resampled;
            if let Some(dsp) = self.dsp.as_mut() {
                dsp.render_interleaved(&mut processed, self.dsp_effects);
            }

            // Apply WSOLA pitch-preserving speed scaling.
            let before = out.len();
            self.scaler.process(&processed, out);
            if out.len() > before {
                return Ok(true);
            }
        }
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
