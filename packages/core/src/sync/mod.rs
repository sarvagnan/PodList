//! Protocol 12 HTTP + WebSocket sync engine, device pairing, OS keyring access,
//! standalone feed polling, podcast directory search, and OPML import/export (pod-ejn.4).

pub mod address;
pub mod client;
// Only the desktop session keeps Undo steps.
#[cfg_attr(not(feature = "desktop"), allow(dead_code))]
pub(crate) mod first_merge;
pub mod pager;
pub mod reads;
pub mod standalone;
pub mod transport;

pub use address::{AccessError, PairingLink, ServerAccess, ServerAddress, ServerSession};
pub use client::{
    Health, LibraryPage, PullPage, SyncClient, SyncCompatibilityFailure, SyncError,
    spawn_live_updates,
};
pub use pager::{
    BatchUpdate, Block, Handoff, LibraryPager, ListRequest, ListUpdate, ListWindow, RangeUpdate,
    Want, WindowSource, show_local_state,
};
pub use reads::{ListPage, ListReader, ReadCursors, ServerPodcast, read_podcasts, read_titles};
pub use standalone::{
    StandaloneError, export_opml, import_opml_bytes, refresh_due_feeds, refresh_subscription,
    search_directory, subscribe_feed,
};
pub use transport::{
    HttpTransport, SyncTransport, fetch_artwork_base64, fetch_artwork_png, fetch_episode_audio,
};
