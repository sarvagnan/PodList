//! How Play behaves, the same on every Device since protocol 13. A missing field was never
//! chosen, which differs from a chosen default: only a missing one takes over what a Device
//! had before the choices were shared.

use super::edit_history::{PlayPlacement, PlaylistPlay};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayChoices {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub play_placement: Option<PlayPlacement>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playlist_play: Option<PlaylistPlay>,
    /// Resume with context: go back a little when playing again after a pause.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resume_context: Option<bool>,
}

impl PlayChoices {
    /// The first of each field.
    fn or(self, other: Self) -> Self {
        Self {
            play_placement: self.play_placement.or(other.play_placement),
            playlist_play: self.playlist_play.or(other.playlist_play),
            resume_context: self.resume_context.or(other.resume_context),
        }
    }
}

/// Set the fields given. With `if_unset`, only those that nobody has chosen yet.
pub fn update(
    current: Option<PlayChoices>,
    choices: &PlayChoices,
    if_unset: bool,
) -> Option<PlayChoices> {
    let was = current.clone().unwrap_or_default();
    let next = match if_unset {
        true => was.or(choices.clone()),
        false => choices.clone().or(was),
    };
    if next == PlayChoices::default() {
        return current;
    }
    Some(next)
}

/// What to go by now, with every field present: the shared choice, else this Device's own,
/// else the default.
pub fn resolve(shared: Option<&PlayChoices>, own: &PlayChoices) -> PlayChoices {
    let defaults = PlayChoices {
        play_placement: Some(PlayPlacement::default()),
        playlist_play: Some(PlaylistPlay::default()),
        resume_context: Some(false),
    };
    let shared = shared.cloned().unwrap_or_default();
    shared.or(own.clone()).or(defaults)
}

/// A choice made on this Device that another Device's replaced.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Replaced {
    /// `playPlacement`, `playlistPlay` or `resumeContext`.
    pub setting: &'static str,
    pub from: Value,
    pub to: Value,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Settled {
    pub carry: Option<PlayChoices>,
    pub replaced: Vec<Replaced>,
    /// What to go by, whatever is still to be carried over. Every field is present.
    pub now: PlayChoices,
}

/// What becomes of the choices a person had changed on this Device before they were shared.
/// `own` holds only those, never a default nobody touched. Call it with a State from the server
/// (or a Standalone Device's own) that has no carry waiting to be sent.
///
/// Record `carry` with `ifUnset` when there is one, and keep `own` until a later call, after
/// that was sent, has no `carry`. Then forget `own`, and say what was `replaced`.
pub fn settle(shared: Option<&PlayChoices>, own: &PlayChoices) -> Settled {
    fn field<T: Copy + PartialEq + Serialize>(
        setting: &'static str,
        shared: Option<T>,
        own: Option<T>,
        replaced: &mut Vec<Replaced>,
    ) -> Option<T> {
        let from = own?;
        let Some(to) = shared else {
            return own;
        };
        if to != from {
            replaced.push(Replaced {
                setting,
                from: json!(from),
                to: json!(to),
            });
        }
        None
    }
    let now = resolve(shared, own);
    let shared = shared.cloned().unwrap_or_default();
    let mut replaced = Vec::new();
    let carry = PlayChoices {
        play_placement: field(
            "playPlacement",
            shared.play_placement,
            own.play_placement,
            &mut replaced,
        ),
        playlist_play: field(
            "playlistPlay",
            shared.playlist_play,
            own.playlist_play,
            &mut replaced,
        ),
        resume_context: field(
            "resumeContext",
            shared.resume_context,
            own.resume_context,
            &mut replaced,
        ),
    };
    Settled {
        carry: (carry != PlayChoices::default()).then_some(carry),
        replaced,
        now,
    }
}
