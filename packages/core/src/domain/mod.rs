//! Platform-free PodList domain rules (pod-ejn.2).
//!
//! Covers operations, state merge reducer, Playlist/Entry/Cursor rules,
//! Smart View filters and sorting, undo/redo edit history, audio settings
//! inheritance, listening log and stats, Trash expiry, RSS/Atom/OPML/ID3
//! chapter parsing, episode identity, streaming policy, and `podlist://` deep links.

pub mod artwork;
pub mod downloads;
pub mod edit_history;
pub mod episode_identity;
pub mod feeds;
pub mod id3_chapters;
pub mod links;
pub mod listening;
pub mod mentions;
mod mentions_fold_data;
pub mod opml;
pub mod play_choices;
pub mod playback_contract;
pub mod playback_session;
pub mod playing;
pub mod playlist;
pub mod protocol;
pub mod reducer;
pub mod show_notes;
pub mod stream_policy;
pub mod types;
pub mod view_query;
