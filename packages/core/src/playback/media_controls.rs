//! Cross-platform OS media controls (macOS MPNowPlayingInfoCenter, Windows SMTC,
//! Linux MPRIS) backed by `souvlaki`.

use crate::platform::{MediaControls, NowPlayingMetadata};
use souvlaki::{
    MediaControlEvent, MediaControls as SouvlakiControls, MediaMetadata, MediaPlayback,
    MediaPosition, PlatformConfig, SeekDirection,
};
use std::num::NonZeroIsize;
use std::sync::Mutex;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq)]
pub enum MediaControlAction {
    Play,
    Pause,
    Toggle,
    Stop,
    Skip(f64),
    Seek(f64),
    Next,
    Previous,
}

/// Cross-platform OS media controls wrapper that degrades cleanly to no-op in
/// headless/CI environments where an OS media session cannot be attached.
#[derive(Default)]
pub struct OsMediaControls {
    inner: Mutex<Option<SouvlakiControls>>,
}

fn platform_config(windows: bool, hwnd: Option<NonZeroIsize>) -> Option<PlatformConfig<'static>> {
    // Souvlaki expects a window on Windows and panics instead of returning
    // an error when it is missing. Other platforms do not use an HWND.
    let hwnd = if windows {
        Some(hwnd?.get() as *mut std::ffi::c_void)
    } else {
        None
    };
    Some(PlatformConfig {
        dbus_name: "app.podlist.gpui",
        display_name: "PodList",
        hwnd,
    })
}

impl OsMediaControls {
    pub fn try_new(on_action: impl Fn(MediaControlAction) + Send + 'static) -> Self {
        Self::try_new_with_hwnd(None, on_action)
    }

    pub(crate) fn try_new_with_hwnd(
        hwnd: Option<NonZeroIsize>,
        on_action: impl Fn(MediaControlAction) + Send + 'static,
    ) -> Self {
        // Avoid registering OS Now Playing hooks during automated/headless tests.
        if std::env::var_os("GPUI_CHECK").is_some()
            || std::env::var_os("PODLIST_HEADLESS").is_some()
        {
            return Self::default();
        }

        let Some(config) = platform_config(cfg!(windows), hwnd) else {
            return Self::default();
        };
        let Ok(mut controls) = SouvlakiControls::new(config) else {
            return Self::default();
        };

        let attached = controls.attach(move |event| {
            let mapped = match event {
                MediaControlEvent::Play => Some(MediaControlAction::Play),
                MediaControlEvent::Pause => Some(MediaControlAction::Pause),
                MediaControlEvent::Toggle => Some(MediaControlAction::Toggle),
                MediaControlEvent::Stop => Some(MediaControlAction::Stop),
                MediaControlEvent::Next => Some(MediaControlAction::Next),
                MediaControlEvent::Previous => Some(MediaControlAction::Previous),
                MediaControlEvent::Seek(SeekDirection::Forward) => {
                    Some(MediaControlAction::Skip(30.0))
                }
                MediaControlEvent::Seek(SeekDirection::Backward) => {
                    Some(MediaControlAction::Skip(-15.0))
                }
                MediaControlEvent::SeekBy(SeekDirection::Forward, d) => {
                    Some(MediaControlAction::Skip(d.as_secs_f64()))
                }
                MediaControlEvent::SeekBy(SeekDirection::Backward, d) => {
                    Some(MediaControlAction::Skip(-d.as_secs_f64()))
                }
                MediaControlEvent::SetPosition(MediaPosition(d)) => {
                    Some(MediaControlAction::Seek(d.as_secs_f64()))
                }
                _ => None,
            };
            if let Some(action) = mapped {
                on_action(action);
            }
        });

        if attached.is_err() {
            return Self::default();
        }

        Self {
            inner: Mutex::new(Some(controls)),
        }
    }
}

impl MediaControls for OsMediaControls {
    fn update(&self, metadata: &NowPlayingMetadata) {
        let Ok(mut guard) = self.inner.lock() else {
            return;
        };
        let Some(controls) = guard.as_mut() else {
            return;
        };
        let duration = metadata
            .duration_seconds
            .filter(|d| d.is_finite() && *d > 0.0)
            .map(Duration::from_secs_f64);
        let _ = controls.set_metadata(MediaMetadata {
            title: Some(&metadata.title),
            artist: Some(&metadata.podcast),
            album: Some(&metadata.podcast),
            cover_url: metadata.artwork_url.as_deref(),
            duration,
        });
        let progress = Some(MediaPosition(Duration::from_secs_f64(
            metadata.position_seconds.max(0.0),
        )));
        let playback = if metadata.playing {
            MediaPlayback::Playing { progress }
        } else {
            MediaPlayback::Paused { progress }
        };
        let _ = controls.set_playback(playback);
    }

    fn clear(&self) {
        let Ok(mut guard) = self.inner.lock() else {
            return;
        };
        if let Some(controls) = guard.as_mut() {
            let _ = controls.set_playback(MediaPlayback::Stopped);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_requires_a_real_handle_before_calling_souvlaki() {
        assert!(platform_config(true, None).is_none());
        let hwnd = NonZeroIsize::new(0x1248);
        let config = platform_config(true, hwnd);
        assert_eq!(
            config.and_then(|c| c.hwnd).map(|p| p as isize),
            Some(0x1248)
        );
        assert!(platform_config(false, None).is_some_and(|c| c.hwnd.is_none()));
    }

    #[cfg(windows)]
    #[test]
    fn windows_without_a_window_disables_only_os_controls() {
        let controls = OsMediaControls::try_new(|_| {});
        assert!(controls.inner.lock().is_ok_and(|media| media.is_none()));
        controls.clear();
    }
}
