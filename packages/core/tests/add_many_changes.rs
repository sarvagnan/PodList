use podlist_core::domain::edit_history::{add_many_changes, undo_add_changes};
use podlist_core::domain::playlist::add_entry;
use podlist_core::domain::reducer::apply;
use podlist_core::domain::types::{Change, Entry, Placement, Playlist, State, TimelinePoint};
use proptest::prelude::*;

fn entry(id: usize) -> Entry {
    Entry {
        episode_id: id.to_string(),
        position: id as f64,
        position_at: 1,
    }
}

// The original planner simulated every add. Compare the edits themselves, since
// a redundant move can leave the order unchanged but still record a timeline edit.
fn simulated(ids: &[String], before: &Playlist, placement: Placement) -> Vec<Change> {
    let mut wanted = Vec::new();
    for id in ids {
        if !wanted.contains(id) {
            wanted.push(id.clone());
        }
    }
    let mut order = wanted.clone();
    if placement == Placement::Next {
        order.reverse();
        if !order.is_empty()
            && !before
                .entries
                .iter()
                .any(|e| Some(&e.episode_id) == before.cursor.as_ref())
        {
            order.rotate_right(1);
        }
    }

    let mut result = before.clone();
    let mut changes = Vec::new();
    for id in order {
        result = add_entry(&result, &id, placement, 0).0;
        changes.push(Change::AddEntry {
            playlist_id: before.id.clone(),
            episode_id: id,
            placement,
        });
    }
    let selected: Vec<_> = result
        .entries
        .iter()
        .filter(|e| wanted.contains(&e.episode_id))
        .map(|e| e.episode_id.clone())
        .collect();
    if selected != wanted && !selected.is_empty() {
        let mut after = result
            .entries
            .iter()
            .take_while(|e| e.episode_id != selected[0])
            .last()
            .map(|e| e.episode_id.clone());
        for id in &wanted {
            changes.push(Change::MoveEntry {
                playlist_id: before.id.clone(),
                episode_id: id.clone(),
                after,
            });
            after = Some(id.clone());
        }
    }
    if placement == Placement::Now && !wanted.is_empty() {
        changes.push(Change::SetCursor {
            playlist_id: before.id.clone(),
            episode_id: wanted.first().cloned(),
        });
    }
    changes
}

proptest! {
    #[test]
    fn matches_simulation_with_duplicates_and_missing_or_selected_cursors(
        entries in proptest::collection::vec(0usize..5, 0..9),
        cursor in proptest::option::of(0usize..7),
        selection in proptest::collection::vec(0usize..7, 0..10),
    ) {
        let mut state = State::default();
        let pl = &mut state.playlists[0];
        pl.entries = entries.into_iter().map(entry).collect();
        pl.cursor = cursor.map(|id| id.to_string());
        let ids: Vec<_> = selection.iter().map(usize::to_string).collect();
        for placement in [Placement::Last, Placement::Next, Placement::Now] {
            prop_assert_eq!(add_many_changes(&ids, pl, placement), simulated(&ids, pl, placement));
        }
    }
}

#[test]
fn mixed_selection_keeps_first_occurrence_order_and_undo_restores_positions_and_cursor() {
    let mut state = State::default();
    state.playlists[0].entries = (0..5).map(entry).collect();
    for cursor in [None, Some("1"), Some("2")] {
        state.playlists[0].cursor = cursor.map(str::to_owned);
        let before = &state.playlists[0];
        let ids = ["3", "5", "2", "3", "6"].map(str::to_owned);
        for placement in [Placement::Last, Placement::Next, Placement::Now] {
            let changes = add_many_changes(&ids, before, placement);
            let mut edited = state.clone();
            for change in changes {
                edited = apply(&edited, &change, 2);
            }
            let selected: Vec<_> = edited.playlists[0]
                .entries
                .iter()
                .filter(|e| ids.contains(&e.episode_id))
                .map(|e| e.episode_id.as_str())
                .collect();
            assert_eq!(selected, ["3", "5", "2", "6"]);
            for change in undo_add_changes(before, &ids) {
                edited = apply(&edited, &change, 3);
            }
            assert_eq!(edited.playlists[0].entries, before.entries);
            assert_eq!(edited.playlists[0].cursor, before.cursor);
        }
    }
}

#[test]
fn large_batch_only_adds_once_per_episode() {
    let mut state = State::default();
    let pl = &mut state.playlists[0];
    pl.entries = (0..500).map(entry).collect();
    pl.cursor = Some("5".into());
    pl.timeline = (0..3600)
        .map(|at| TimelinePoint {
            at,
            episode_id: "5".into(),
            position: at as f64,
        })
        .collect();
    let ids: Vec<_> = (500..1000).map(|id| id.to_string()).collect();
    for placement in [Placement::Last, Placement::Next] {
        let changes = add_many_changes(&ids, pl, placement);
        assert_eq!(changes.len(), ids.len());
        for (index, change) in changes.iter().enumerate() {
            let i = if placement == Placement::Next {
                ids.len() - 1 - index
            } else {
                index
            };
            assert_eq!(
                change,
                &Change::AddEntry {
                    playlist_id: pl.id.clone(),
                    episode_id: ids[i].clone(),
                    placement,
                }
            );
        }
    }
}
