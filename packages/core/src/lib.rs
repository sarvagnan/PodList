//! Portable Rust core for PodList clients.
//!
//! `podlist-core` owns domain rules, local SQLite storage, protocol 13 sync,
//! playback orchestration, OS capability traits, and the session command/event
//! actor. It intentionally has zero UI or OS-toolkit dependencies so desktop
//! (GPUI) and future mobile (UniFFI) shells can share one core.

#[cfg(feature = "desktop")]
pub mod automation;
pub mod domain;
#[cfg(any(feature = "sync", feature = "playback"))]
pub mod http;
pub mod platform;
#[cfg(feature = "playback")]
pub mod playback;
/// The unit tests use the same host as those in `tests`.
#[cfg(all(test, feature = "playback"))]
extern crate self as podlist_core;
#[cfg(kani)]
mod proofs;
#[cfg(feature = "desktop")]
pub mod session;
#[cfg(feature = "storage")]
pub mod storage;
#[cfg(feature = "sync")]
pub mod sync;

#[cfg(feature = "playback")]
pub use podlist_audio as audio;

#[cfg(all(test, feature = "playback"))]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod miri_unit_tests {
    use crate::domain::edit_history::inverse_changes;
    use crate::domain::id3_chapters::{from_id3, id3_tag_byte_length};
    use crate::domain::mentions::fold;
    use crate::domain::playlist::{add_entry, move_entry, remove_entry};
    use crate::domain::reducer::apply;
    use crate::domain::types::{
        Change, DEFAULT_PLAYLIST_ID, Placement, PlaybackSettings, Playlist, State,
    };
    use crate::playback::{WsolaTimeScaler, audio_dsp_available};

    #[test]
    fn pure_domain_and_dsp_under_miri() {
        assert!(audio_dsp_available());

        let pl = Playlist {
            id: DEFAULT_PLAYLIST_ID.into(),
            name: "Default".into(),
            is_default: true,
            clear_on_played: true,
            entries: Vec::new(),
            cursor: None,
            history: Vec::new(),
            timeline: Vec::new(),
            edits: None,
        };
        let (pl, changed) = add_entry(&pl, "ep-1", Placement::Now, 1_000);
        assert!(changed);
        let (pl, _) = add_entry(&pl, "ep-2", Placement::Last, 2_000);
        let (pl, moved) = move_entry(&pl, "ep-2", None);
        assert!(moved);
        assert_eq!(pl.entries[0].episode_id, "ep-2");
        let (pl, removed) = remove_entry(&pl, "ep-2");
        assert!(removed);
        assert_eq!(pl.entries.len(), 1);

        let st = State::initial(PlaybackSettings::default());
        let ch = Change::SetStar {
            episode_id: "ep-1".into(),
            starred: true,
        };
        let inv = inverse_changes(&st, &ch, 1_000);
        let st2 = apply(&st, &ch, 1_000);
        let st3 = inv.iter().fold(st2, |acc, c| apply(&acc, c, 1_001));
        assert!(!st3.episode_states.get("ep-1").is_some_and(|e| e.starred));

        assert_eq!(fold("Café Résumé"), "cafe resume");
        assert!(id3_tag_byte_length(b"ID3\x04\x00\x00\x00\x00\x00\x10") == Some(26));
        assert!(from_id3(b"not-id3").is_empty());

        let mut scaler = WsolaTimeScaler::new(16_000, 1.5);
        let input = vec![0.25_f32; 4096];
        let mut output = Vec::new();
        scaler.process(&input, &mut output);
        assert!(!output.is_empty());
        assert!(output.iter().all(|s| s.is_finite()));
    }
}
