//! Lucide icons (ISC, see assets/icons/LICENSE-lucide), the set the web and
//! Electron clients use, embedded so the app needs no asset files at run time.
//! Regenerate the SVGs from `lucide-react` with the same names.

use gpui::{AssetSource, Result, SharedString, Styled, Svg, px, rgb, svg};
use std::borrow::Cow;

pub struct Assets;

macro_rules! icons {
    ($($name:literal),* $(,)?) => {
        pub const ICONS: &[&str] = &[$($name),*];
        fn bytes(name: &str) -> Option<&'static [u8]> {
            match name {
                $($name => Some(include_bytes!(concat!("../../assets/icons/", $name, ".svg"))),)*
                _ => None,
            }
        }
    };
}

icons!(
    "arrow-down-to-line",
    "arrow-left",
    "chart-column",
    "check",
    "chevron-down",
    "circle-check",
    "clock",
    "download",
    "ellipsis",
    "external-link",
    "gauge",
    "keyboard",
    "laptop",
    "library",
    "link",
    "list-end",
    "list-music",
    "list-start",
    "loader-circle",
    "moon",
    "panel-left",
    "panel-right",
    "pause-fill",
    "pause",
    "pencil",
    "play-fill",
    "play",
    "plus",
    "redo-2",
    "refresh-cw",
    "rotate-ccw",
    "rotate-cw",
    "search",
    "settings",
    "skip-back-fill",
    "skip-back",
    "skip-forward-fill",
    "skip-forward",
    "smartphone",
    "square-fill",
    "square",
    "star-fill",
    "star",
    "tablet",
    "trash",
    "undo-2",
    "x",
);

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(path
            .strip_prefix("icons/")
            .and_then(|p| p.strip_suffix(".svg"))
            .and_then(bytes)
            .map(Cow::Borrowed))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(if path.trim_end_matches('/') == "icons" {
            ICONS
                .iter()
                .map(|n| format!("icons/{n}.svg").into())
                .collect()
        } else {
            Vec::new()
        })
    }
}

/// A monochrome icon tinted with `color`.
pub fn icon(name: &'static str, size: f32, color: u32) -> Svg {
    svg()
        .path(format!("icons/{name}.svg"))
        .size(px(size))
        .flex_none()
        .text_color(rgb(color))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_loads_as_svg() {
        for name in ICONS {
            let data = Assets.load(&format!("icons/{name}.svg")).ok().flatten();
            let text =
                String::from_utf8(data.map(|d| d.to_vec()).unwrap_or_default()).unwrap_or_default();
            assert!(text.starts_with("<svg"), "{name}");
        }
        assert!(Assets.load("icons/missing.svg").ok().flatten().is_none());
        assert_eq!(
            Assets.list("icons").map(|l| l.len()).unwrap_or(0),
            ICONS.len()
        );
    }
}
