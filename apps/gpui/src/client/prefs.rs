//! Window presentation preferences kept on this computer, outside Library
//! State and sync, like Electron's app config: appearance, text size and the
//! two side panes. Also whether this computer may load audio ahead.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub appearance: Appearance,
    pub zoom: f32,
    pub sidebar_hidden: bool,
    pub inspector_hidden: bool,
    pub panel_width: f32,
    pub high_contrast: bool,
    pub reduce_motion: bool,
    /// Getting Started was dismissed and stays hidden on the opening screen.
    pub guide_dismissed: bool,
    /// The start of the next Episode may be fetched before its turn.
    pub lookahead: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            appearance: Appearance::System,
            zoom: 1.,
            sidebar_hidden: false,
            inspector_hidden: false,
            panel_width: super::ui::PANEL_WIDTH,
            high_contrast: false,
            reduce_motion: false,
            guide_dismissed: false,
            lookahead: true,
        }
    }
}

fn path() -> PathBuf {
    podlist_core::storage::default_data_dir().join("gpui-window.json")
}

/// App preferences can strengthen, but never weaken, OS accessibility settings.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Display {
    pub high_contrast: bool,
    pub reduce_motion: bool,
}

impl Display {
    #[cfg(target_os = "macos")]
    pub fn system() -> Self {
        let workspace = objc2_app_kit::NSWorkspace::sharedWorkspace();
        Self {
            high_contrast: workspace.accessibilityDisplayShouldIncreaseContrast(),
            reduce_motion: workspace.accessibilityDisplayShouldReduceMotion(),
        }
    }

    #[cfg(not(target_os = "macos"))]
    pub fn system() -> Self {
        Self::default()
    }
}

impl Prefs {
    pub fn load() -> Self {
        Self::parse(&std::fs::read_to_string(path()).unwrap_or_default())
    }

    pub fn parse(text: &str) -> Self {
        let mut prefs: Self = serde_json::from_str(text).unwrap_or_default();
        if !(0.8..=1.5).contains(&prefs.zoom) {
            prefs.zoom = 1.;
        }
        prefs.panel_width = prefs.panel_width.clamp(260., 440.);
        prefs
    }

    pub fn save(&self) {
        let path = path();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookahead_stays_off_once_turned_off() {
        assert!(Prefs::parse(r#"{"zoom":1.1}"#).lookahead, "An older file");
        let off = Prefs {
            lookahead: false,
            ..Default::default()
        };
        let text = serde_json::to_string(&off).unwrap_or_default();
        assert_eq!(Prefs::parse(&text), off);
    }

    #[test]
    fn unknown_or_out_of_range_values_fall_back() {
        assert_eq!(Prefs::parse(""), Prefs::default());
        let p = Prefs::parse(r#"{"appearance":"dark","zoom":9,"sidebar_hidden":true}"#);
        assert_eq!(p.appearance, Appearance::Dark);
        assert_eq!(p.zoom, 1.);
        assert!(p.sidebar_hidden);
        assert_eq!(p.panel_width, 400.);
        assert_eq!(Prefs::parse(r#"{"panel_width": 70}"#).panel_width, 260.);
        assert_eq!(Prefs::parse(r#"{"panel_width": 500}"#).panel_width, 440.);
        let p = Prefs::parse(r#"{"appearance":"sepia"}"#);
        assert_eq!(p, Prefs::default());
    }
}
