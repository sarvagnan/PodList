//! Portable Rust audio playback engine (pod-ejn.5).
//!
//! Streams HTTP byte ranges or local downloaded files through Symphonia,
//! processes decoded PCM via `podlist-audio` trimming + DSP + WSOLA pitch-preserving
//! speed scaling, outputs via `cpal`, and publishes OS media controls via `souvlaki`.

pub mod decoder;
mod demux;
pub mod engine;
mod frames;
mod gain_map;
mod gain_scan;
pub mod media_controls;
mod priming;
mod seek_index;
mod seek_table;
mod speech;
pub mod stream;
pub mod time_scale;
mod timeline;
mod trail;

pub use decoder::{AudioDecoder, DecoderError};
pub use engine::{AudioTrack, PlaybackCommand, PlaybackEngine, PlaybackEvent, SleepMode};
pub use gain_scan::DownloadGains;
pub use media_controls::{MediaControlAction, OsMediaControls};
pub use stream::AudioInput;
pub use time_scale::WsolaTimeScaler;
pub use timeline::SourceSpan;

/// Verify that `podlist-audio` links and exposes its safe DSP processor cleanly.
pub fn audio_dsp_available() -> bool {
    let Some(mut processor) = podlist_audio::StreamProcessor::new(48_000, 2) else {
        return false;
    };
    let mut left = [0.0_f32; 64];
    let mut right = [0.0_f32; 64];
    processor.render_planar(&mut left, &mut right, podlist_audio::Effects::default());
    processor.channels() == 2
}
