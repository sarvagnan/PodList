//! Protocol 14 HTTP + WebSocket sync engine, device pairing, OS keyring access,
//! standalone feed polling, podcast directory search, and OPML import/export (pod-ejn.4).

pub mod address;
pub mod chapters;
pub mod client;
// Only the desktop session keeps Undo steps in here.
#[cfg_attr(not(feature = "desktop"), allow(dead_code))]
pub(crate) mod first_merge;
pub mod pager;
pub mod playing;
mod read_ahead;
pub mod reads;
pub mod reversible;
mod socket;
pub mod standalone;
pub mod transport;

pub use address::{AccessError, PairingLink, ServerAccess, ServerAddress, ServerSession};
pub use chapters::look_up_chapters;
pub use client::{
    Health, ImportStep, LibraryPage, PullPage, SyncClient, SyncCompatibilityFailure, SyncError,
    spawn_live_updates,
};
pub use pager::{
    BatchUpdate, Block, Handoff, LibraryPager, ListRequest, ListUpdate, ListWindow, RangeUpdate,
    Want, WindowSource, show_local_state,
};
pub use playing::{PlayingClient, PlayingHost};
pub use reads::{ListPage, ListReader, ReadCursors, ServerPodcast, read_podcasts, read_titles};
pub use reversible::{Edit, EditError, Edited};
#[cfg(feature = "desktop")]
pub(crate) use standalone::{FEEDS_AT_ONCE, check_feeds, refresh_subscription_with_db_mutex};
pub use standalone::{
    FeedRefresh, StandaloneError, bring_episode_with_db_mutex, export_opml, import_opml_bytes,
    refresh_due_feeds, refresh_due_feeds_with_db_mutex, refresh_feed_with_db_mutex,
    refresh_subscription, search_directory, subscribe_feed, subscribe_feed_with_db_mutex,
    unsubscribe_feed,
};
pub use transport::{
    HttpTransport, SyncTransport, fetch_artwork_base64, fetch_artwork_png, fetch_episode_audio,
};
