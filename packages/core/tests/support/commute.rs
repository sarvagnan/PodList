use podlist_core::domain::types::{Entry, PlaybackSettings, Playlist, State};
use podlist_core::storage::LocalDatabase;

/// A standalone Library with a Commute playlist that keeps Played Entries.
pub fn seed_queue<'a>(db: &mut LocalDatabase, tracks: impl Iterator<Item = (&'a str, f64)>) {
    let mut state = State::initial(PlaybackSettings::default());
    let entries: Vec<_> = tracks
        .map(|(id, position)| Entry {
            episode_id: id.into(),
            position,
            position_at: 1,
        })
        .collect();
    state.playlists.push(Playlist {
        id: "q".into(),
        name: "Commute".into(),
        is_default: false,
        clear_on_played: false,
        cursor: Some(entries[0].episode_id.clone()),
        entries,
        rewind_history: false,
        history: Vec::new(),
        timeline: Vec::new(),
        edits: None,
    });
    db.save_state(&state).unwrap();
}
