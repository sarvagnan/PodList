#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use podlist_core::domain::edit_history::inverse_changes;
use podlist_core::domain::feeds::parse_feed;
use podlist_core::domain::id3_chapters::from_id3;
use podlist_core::domain::links::{PodListLink, web_url};
use podlist_core::domain::mentions::fold as fold_for_mentions;
use podlist_core::domain::opml;
use podlist_core::domain::playlist::{add_entry, move_entry, remove_entry, set_cursor};
use podlist_core::domain::reducer::apply;
use podlist_core::domain::types::{
    Change, DEFAULT_PLAYLIST_ID, Placement, PlaybackSettings, PlayedSource, Playlist, State,
};
use podlist_core::playback::WsolaTimeScaler;
use podlist_core::sync::{PairingLink, ServerAddress};
use proptest::prelude::*;
use std::collections::HashSet;

#[derive(Debug, Clone)]
enum PlaylistOp {
    Add { ep: u8, placement: Placement },
    Move { ep: u8, after: Option<u8> },
    Remove { ep: u8 },
    Cursor { ep: Option<u8> },
}

fn arb_placement() -> impl Strategy<Value = Placement> {
    prop_oneof![
        Just(Placement::Now),
        Just(Placement::Next),
        Just(Placement::Last),
    ]
}

fn arb_playlist_op() -> impl Strategy<Value = PlaylistOp> {
    prop_oneof![
        (0u8..12, arb_placement()).prop_map(|(ep, placement)| PlaylistOp::Add { ep, placement }),
        (0u8..12, proptest::option::of(0u8..12))
            .prop_map(|(ep, after)| PlaylistOp::Move { ep, after }),
        (0u8..12).prop_map(|ep| PlaylistOp::Remove { ep }),
        proptest::option::of(0u8..12).prop_map(|ep| PlaylistOp::Cursor { ep }),
    ]
}

proptest! {
    #[test]
    fn playlist_operations_preserve_uniqueness_and_valid_cursor(
        ops in proptest::collection::vec(arb_playlist_op(), 1..60)
    ) {
        let mut pl = Playlist {
            id: DEFAULT_PLAYLIST_ID.into(),
            name: "Default".into(),
            is_default: true,
            clear_on_played: true,
            entries: Vec::new(),
            cursor: None,
            rewind_history: false,
            history: Vec::new(),
            timeline: Vec::new(),
            edits: None,
        };

        for op in ops {
            match op {
                PlaylistOp::Add { ep, placement } => {
                    let id = format!("ep-{ep}");
                    let (next, _) = add_entry(&pl, &id, placement, 1_000);
                    pl = next;
                }
                PlaylistOp::Move { ep, after } => {
                    let id = format!("ep-{ep}");
                    let after_id = after.map(|a| format!("ep-{a}"));
                    let (next, _) = move_entry(&pl, &id, after_id.as_deref());
                    pl = next;
                }
                PlaylistOp::Remove { ep } => {
                    let id = format!("ep-{ep}");
                    let before_len = pl.entries.len();
                    let existed = pl.entries.iter().any(|e| e.episode_id == id);
                    let (next, changed) = remove_entry(&pl, &id);
                    prop_assert_eq!(changed, existed);
                    prop_assert_eq!(next.entries.len(), if existed { before_len - 1 } else { before_len });
                    pl = next;
                }
                PlaylistOp::Cursor { ep } => {
                    let id = ep.map(|e| format!("ep-{e}"));
                    let (next, _) = set_cursor(&pl, id.as_deref());
                    pl = next;
                }
            }

            // Invariant 1: entries contain no duplicate episode IDs.
            let unique: HashSet<&str> = pl.entries.iter().map(|e| e.episode_id.as_str()).collect();
            prop_assert_eq!(unique.len(), pl.entries.len());

            // Invariant 2: cursor, when set, always points to an entry in the playlist.
            if let Some(ref cur) = pl.cursor {
                prop_assert!(unique.contains(cur.as_str()));
            }
        }
    }

    #[test]
    fn reducer_inverse_changes_roundtrip_star_and_played(
        ep_id in "[a-z0-9-]{1,12}",
        star_first in any::<bool>(),
        played_first in any::<bool>(),
        at in 1_000_000_000_000i64..2_000_000_000_000i64,
    ) {
        let mut base = State::initial(PlaybackSettings::default());
        base = apply(&base, &Change::SetStar { episode_id: ep_id.clone(), starred: star_first }, at);
        if played_first {
            base = apply(&base, &Change::MarkPlayed { episode_id: ep_id.clone(), source: PlayedSource::User {} }, at);
        }

        // Toggle star and invert.
        let toggle_star = Change::SetStar { episode_id: ep_id.clone(), starred: !star_first };
        let inv_star = inverse_changes(&base, &toggle_star, at + 1);
        let after_star = apply(&base, &toggle_star, at + 1);
        let restored_star = inv_star.iter().fold(after_star, |st, ch| apply(&st, ch, at + 2));
        let before_starred = base.episode_states.get(&ep_id).is_some_and(|s| s.starred);
        let restored_starred = restored_star.episode_states.get(&ep_id).is_some_and(|s| s.starred);
        prop_assert_eq!(restored_starred, before_starred);

        // Toggle played and invert.
        let toggle_played = if played_first {
            Change::MarkUnplayed { episode_id: ep_id.clone() }
        } else {
            Change::MarkPlayed { episode_id: ep_id.clone(), source: PlayedSource::User {} }
        };
        let inv_played = inverse_changes(&base, &toggle_played, at + 1);
        let after_played = apply(&base, &toggle_played, at + 1);
        let restored_played = inv_played.iter().fold(after_played, |st, ch| apply(&st, ch, at + 2));
        let before_is_played = base.episode_states.get(&ep_id).is_some_and(|s| s.played.is_some());
        let restored_is_played = restored_played.episode_states.get(&ep_id).is_some_and(|s| s.played.is_some());
        prop_assert_eq!(restored_is_played, before_is_played);
    }

    #[test]
    fn mentions_folding_is_idempotent_and_never_panics(input in "\\PC{0,128}") {
        let once = fold_for_mentions(&input);
        let twice = fold_for_mentions(&once);
        prop_assert_eq!(&once, &twice);
        prop_assert!(!once.chars().any(|c| c.is_ascii_uppercase()));
    }

    #[test]
    fn parsers_never_panic_on_arbitrary_inputs(
        text in "\\PC{0,256}",
        bytes in proptest::collection::vec(any::<u8>(), 0..512),
    ) {
        let _ = parse_feed(&text);
        if let Ok(decoded) = opml::decode(&bytes) {
            let _ = opml::read(&decoded);
        }
        let _ = from_id3(&bytes);
        // Also test forged ID3v2.4 prefix with random payload.
        let mut forged = b"ID3\x04\x00\x00".to_vec();
        forged.extend_from_slice(&bytes);
        let _ = from_id3(&forged);
        let _ = PodListLink::parse(&text);
        let _ = web_url(Some(&text));
        let _ = ServerAddress::parse(&text, false);
        let _ = PairingLink::parse(&text);
    }

    #[test]
    fn wsola_time_scaler_produces_finite_stereo_frames_without_panicking(
        speed in 0.5f64..=3.0f64,
        frames in 64usize..2048usize,
        amp in 0.0f32..=1.0f32,
    ) {
        let mut scaler = WsolaTimeScaler::new(48_000, speed);
        let mut input = Vec::with_capacity(frames * 2);
        for i in 0..frames {
            let s = (i as f32 * 0.05).sin() * amp;
            input.push(s);
            input.push(-s);
        }
        let mut out = Vec::new();
        scaler.process(&input, &mut out);
        prop_assert!(out.len().is_multiple_of(2));
        prop_assert!(out.iter().all(|s| s.is_finite() && s.abs() <= 2.5));
    }
}
