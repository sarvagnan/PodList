//! Protocol 12 HTTP + WebSocket sync engine, device pairing, OS keyring access,
//! standalone feed polling, podcast directory search, and OPML import/export (pod-ejn.4).

pub mod address;
pub mod client;
pub mod standalone;
pub mod transport;

pub use address::{AccessError, PairingLink, ServerAccess, ServerAddress, ServerSession};
pub use client::{
    Health, LibraryPage, PullPage, SyncClient, SyncCompatibilityFailure, SyncError,
    spawn_live_updates,
};
pub use standalone::{
    StandaloneError, export_opml, import_opml_bytes, refresh_due_feeds, refresh_subscription,
    search_directory, subscribe_feed,
};
pub use transport::{
    HttpTransport, SyncTransport, fetch_artwork_base64, fetch_artwork_png, fetch_episode_audio,
};
