//! Local SQLite storage, FTS5 search, 64-row paging, artwork cache, and
//! offline downloads (pod-ejn.3).
//!
//! Uses the shared PodList SQLite schema (mirroring `Sql.ts`,
//! `SharedSchema.swift`, and `SharedSchema.kt`) plus covering and FTS5 indexes.

pub mod cache;
pub mod database;
mod edit_state;
#[cfg(feature = "sync")]
pub(crate) mod import;
pub(crate) mod importing;
#[cfg(feature = "sync")]
pub(crate) mod log_keeper;
pub(crate) mod notes;
pub mod order;
mod provisional;
pub mod schema;
pub mod sqlite_bridge;
mod together;

pub use cache::{ArtworkCache, DownloadFiles, default_data_dir, plain_show_notes};
#[cfg(feature = "sync")]
pub(crate) use database::Importing;
/// For a connection that isn't Rust's. Call it each time that one finds the Library locked.
pub use database::turns::waiting as waiting_for_lock;
pub use database::{
    ChapterLookup, DownloadRecord, EpisodeDetail, EpisodeSummary, FeedPollRecord, LocalDatabase,
    StorageError,
};
pub(crate) use edit_state::EditState;
pub use order::{
    BLOCK_SIZE, BatchSelection, EpisodeListQuery, EpisodeOrder, FirstPage, OrderStamp, PAGE_SIZE,
};
#[cfg(feature = "desktop")]
pub(crate) use provisional::Facts;
pub use sqlite_bridge::{
    SqlBridgeResult, SqlBridgeValue, SqlTableChange, SqliteBridge, WalCheckpointResult,
};
pub use together::ListStart;
