//! Pure rules for Podcast settings and the Library page: the choices offered (named
//! as on the web), the payloads they send, grouping by Download Rule, and the
//! Podcasts ticked for a bulk change.

use super::session::ToolPodcastRow;
use podlist_core::domain::types::{AudioChoices, PlaybackSettingsOverride};
use serde_json::{Value, json};

/// (mode, name, what it does) for each Download Rule (web `ruleNames`).
pub const RULES: [(&str, &str, &str); 3] = [
    ("never", "Stream", "Episodes play from the internet"),
    (
        "onEntry",
        "When added to a Playlist",
        "Stored while they’re in a Playlist",
    ),
    (
        "allNew",
        "Download every new Episode",
        "Stored as they’re published, until Played",
    ),
];
/// Library groups, most stored first, as on the web.
pub const GROUP_ORDER: [&str; 3] = ["allNew", "onEntry", "never"];
/// (label, keep at most; 0 keeps all) under Download every new Episode.
pub const KEEP: [(&str, usize); 5] = [
    ("Newest 3", 3),
    ("Newest 5", 5),
    ("Newest 10", 10),
    ("Newest 20", 20),
    ("All new ones", 0),
];
pub const DEFAULT_THRESHOLD: f64 = 30.;
pub const THRESHOLDS: [f64; 6] = [0., 10., 30., 60., 120., 300.];
pub const SPEEDS: [f64; 8] = [0.8, 1., 1.2, 1.5, 1.75, 2., 2.5, 3.];
pub const SKIPS: [f64; 7] = [0., 15., 30., 45., 60., 90., 120.];

/// (key, label, help, options as (value, name)) for the audio effects (web `AudioFields`).
pub type AudioField = (
    &'static str,
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);
const SWITCH: &[(&str, &str)] = &[("false", "Off"), ("true", "On")];
pub const AUDIO: [AudioField; 4] = [
    (
        "trimSilence",
        "Trim silence",
        "Speed through longer pauses while keeping the original Episode timeline.",
        &[
            ("off", "Off"),
            ("gentle", "Gentle"),
            ("balanced", "Balanced"),
            ("aggressive", "Aggressive"),
        ],
    ),
    (
        "normalizeVolume",
        "Normalize volume",
        "Even out recordings. Volume boost pauses while this is on.",
        SWITCH,
    ),
    (
        "enhanceSpeech",
        "Enhance speech",
        "Bring voices forward and soften loud passages.",
        &[("off", "Off"), ("light", "Light"), ("strong", "Strong")],
    ),
    (
        "monoAudio",
        "Mono audio",
        "Hear both channels in either ear.",
        SWITCH,
    ),
];

pub fn rule_name(mode: &str) -> &'static str {
    RULES
        .iter()
        .find(|(m, ..)| *m == mode)
        .map_or(RULES[0].1, |r| r.1)
}

pub fn rule_help(mode: &str) -> &'static str {
    RULES
        .iter()
        .find(|(m, ..)| *m == mode)
        .map_or(RULES[0].2, |r| r.2)
}

fn number(n: f64) -> String {
    let text = format!("{n:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

pub fn speed_label(speed: f64) -> String {
    format!("{}×", number(speed))
}

pub fn skip_label(seconds: f64) -> String {
    if seconds <= 0. {
        "Off".into()
    } else {
        format!("{} seconds", number(seconds))
    }
}

pub fn threshold_label(seconds: f64) -> String {
    if seconds <= 0. {
        "At the very end".into()
    } else {
        format!("Last {} seconds", number(seconds))
    }
}

pub fn on_off(on: bool) -> &'static str {
    if on { "On" } else { "Off" }
}

/// The `setSubscriptionOverrides` payload: both values replace what the Podcast had.
pub fn overrides_json(playback: &PlaybackSettingsOverride, threshold: Option<f64>) -> String {
    json!({ "playbackSettings": playback, "playedThreshold": threshold }).to_string()
}

/// The Podcast's audio choice for `key` as an option value, or `None` for Default.
pub fn audio_value(choices: &AudioChoices, key: &str) -> Option<String> {
    match serde_json::to_value(choices).ok()?.get(key)? {
        Value::Bool(b) => Some(b.to_string()),
        Value::String(s) => Some(s.clone()),
        _ => None,
    }
}

/// `choices` with `key` set to an option value, or cleared back to Default.
pub fn with_audio(choices: &AudioChoices, key: &str, value: Option<&str>) -> AudioChoices {
    let mut map = match serde_json::to_value(choices) {
        Ok(Value::Object(map)) => map,
        _ => Default::default(),
    };
    match value {
        None => {
            map.remove(key);
        }
        Some(v @ ("true" | "false")) => {
            map.insert(key.into(), Value::Bool(v == "true"));
        }
        Some(v) => {
            map.insert(key.into(), Value::String(v.into()));
        }
    }
    serde_json::from_value(Value::Object(map)).unwrap_or_else(|_| choices.clone())
}

/// The option name for an audio value of `field`.
pub fn audio_name(field: &AudioField, value: &str) -> &'static str {
    field
        .3
        .iter()
        .find(|(v, _)| *v == value)
        .map_or(field.3[0].1, |o| o.1)
}

/// Subscribed Podcasts by Download Rule, in `GROUP_ORDER`, leaving out empty groups.
pub fn groups(podcasts: &[ToolPodcastRow]) -> Vec<(&'static str, Vec<usize>)> {
    GROUP_ORDER
        .iter()
        .map(|mode| {
            let known = |m: &str| RULES.iter().any(|(r, ..)| *r == m);
            let rows = podcasts
                .iter()
                .enumerate()
                .filter(|(_, p)| {
                    p.download_mode == *mode || (*mode == "never" && !known(&p.download_mode))
                })
                .map(|(i, _)| i)
                .collect::<Vec<_>>();
            (*mode, rows)
        })
        .filter(|(_, rows)| !rows.is_empty())
        .collect()
}

/// Podcasts ticked on the Library page for a bulk Download Rule change.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ticks {
    ids: Vec<String>,
    /// The rule the bulk bar applies.
    pub mode: Option<&'static str>,
}

impl Ticks {
    pub fn any(&self) -> bool {
        !self.ids.is_empty()
    }
    pub fn has(&self, id: &str) -> bool {
        self.ids.iter().any(|t| t == id)
    }

    pub fn toggle(&mut self, id: &str) {
        if let Some(i) = self.ids.iter().position(|t| t == id) {
            self.ids.remove(i);
        } else {
            self.ids.push(id.to_owned());
        }
    }

    pub fn set_all(&mut self, podcasts: &[ToolPodcastRow]) {
        self.ids = podcasts.iter().map(|p| p.id.clone()).collect();
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Ticked Podcasts still in the Library, in Library order.
    pub fn chosen(&self, podcasts: &[ToolPodcastRow]) -> Vec<String> {
        podcasts
            .iter()
            .filter(|p| self.has(&p.id))
            .map(|p| p.id.clone())
            .collect()
    }

    /// The rule to apply: the one picked, or the most common among the ticked.
    pub fn mode(&self, podcasts: &[ToolPodcastRow]) -> &'static str {
        if let Some(mode) = self.mode {
            return mode;
        }
        let ticked = podcasts.iter().filter(|p| self.has(&p.id));
        let mut counts = [0usize; 3];
        for p in ticked {
            if let Some(i) = RULES.iter().position(|(m, ..)| *m == p.download_mode) {
                counts[i] += 1;
            }
        }
        // Offer a change: the rule fewest ticked Podcasts already have.
        let i = (0..3).min_by_key(|i| (counts[*i], *i)).unwrap_or(1);
        RULES[i].0
    }
}

/// "Set Downloads…" toast after a bulk change.
pub fn bulk_message(mode: &str, count: usize) -> String {
    if count == 1 {
        format!("Downloads set to “{}”", rule_name(mode))
    } else {
        format!(
            "Downloads set to “{}” for {count} Podcasts",
            rule_name(mode)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;
    use podlist_core::domain::types::{EnhanceSpeech, TrimSilence};

    fn pod(id: &str, mode: &str) -> ToolPodcastRow {
        ToolPodcastRow {
            id: id.into(),
            title: id.into(),
            download_mode: mode.into(),
            ..Default::default()
        }
    }

    #[test]
    fn labels_follow_the_web() {
        assert_eq!(speed_label(1.), "1×");
        assert_eq!(speed_label(1.75), "1.75×");
        assert_eq!(speed_label(1.2), "1.2×");
        assert_eq!(skip_label(0.), "Off");
        assert_eq!(skip_label(45.), "45 seconds");
        assert_eq!(threshold_label(0.), "At the very end");
        assert_eq!(threshold_label(300.), "Last 300 seconds");
        assert_eq!(rule_name("allNew"), "Download every new Episode");
        assert_eq!(rule_name("bogus"), "Stream");
    }

    #[test]
    fn overrides_payload_matches_the_change() {
        let o = PlaybackSettingsOverride {
            speed: Some(1.5),
            ..Default::default()
        };
        let v: Value = serde_json::from_str(&overrides_json(&o, None)).unwrap();
        assert_eq!(v["playbackSettings"], json!({ "speed": 1.5 }));
        assert_eq!(v["playedThreshold"], Value::Null);
        let v: Value =
            serde_json::from_str(&overrides_json(&Default::default(), Some(60.))).unwrap();
        assert_eq!(v["playbackSettings"], json!({}));
        assert_eq!(v["playedThreshold"], json!(60.));
    }

    #[test]
    fn audio_choices_set_and_clear() {
        let none = AudioChoices::default();
        assert_eq!(audio_value(&none, "trimSilence"), None);
        let trim = with_audio(&none, "trimSilence", Some("balanced"));
        assert_eq!(trim.trim_silence, Some(TrimSilence::Balanced));
        let both = with_audio(&trim, "monoAudio", Some("true"));
        assert_eq!(both.mono_audio, Some(true));
        assert_eq!(audio_value(&both, "monoAudio").as_deref(), Some("true"));
        let speech = with_audio(&both, "enhanceSpeech", Some("light"));
        assert_eq!(speech.enhance_speech, Some(EnhanceSpeech::Light));
        let cleared = with_audio(&speech, "trimSilence", None);
        assert_eq!(cleared.trim_silence, None);
        assert_eq!(cleared.mono_audio, Some(true));
        assert_eq!(audio_name(&AUDIO[0], "gentle"), "Gentle");
    }

    #[test]
    fn library_groups_by_rule_most_stored_first() {
        let pods = [
            pod("a", "never"),
            pod("b", "allNew"),
            pod("c", "never"),
            pod("d", "odd"),
        ];
        let g = groups(&pods);
        assert_eq!(g.len(), 2);
        assert_eq!(g[0].0, "allNew");
        assert_eq!(g[0].1.len(), 1);
        assert_eq!(g[1].0, "never");
        let ids: Vec<_> = g[1].1.iter().map(|&i| pods[i].id.as_str()).collect();
        assert_eq!(ids, ["a", "c", "d"]);
    }

    #[test]
    fn ticks_follow_the_library() {
        let pods = [pod("a", "never"), pod("b", "never"), pod("c", "allNew")];
        let mut t = Ticks::default();
        t.toggle("c");
        t.toggle("a");
        t.toggle("gone");
        assert_eq!(t.chosen(&pods), ["a", "c"]);
        // Ticked rules: one Stream, one every new Episode; offer the one neither has.
        assert_eq!(t.mode(&pods), "onEntry");
        t.mode = Some("allNew");
        assert_eq!(t.mode(&pods), "allNew");
        t.toggle("a");
        assert_eq!(t.chosen(&pods), ["c"]);
        t.set_all(&pods);
        assert_eq!(t.chosen(&pods).len(), 3);
        t.clear();
        assert!(t.chosen(&pods).is_empty() && t.mode.is_none());
        assert_eq!(
            bulk_message("never", 3),
            "Downloads set to “Stream” for 3 Podcasts"
        );
    }
}
