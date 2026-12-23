//! Local SQLite storage, FTS5 search, 64-row paging, artwork cache, and
//! offline downloads (pod-ejn.3).
//!
//! Uses the shared PodList SQLite schema (mirroring `Sql.ts`,
//! `SharedSchema.swift`, and `SharedSchema.kt`) plus covering and FTS5 indexes.

pub mod cache;
pub mod database;
pub mod order;
pub mod schema;
pub mod sqlite_bridge;

pub use cache::{ArtworkCache, DownloadFiles, default_data_dir, plain_show_notes};
pub use database::{
    DownloadRecord, EpisodeDetail, EpisodeSummary, FeedPollRecord, LocalDatabase, StorageError,
};
pub use order::{
    BLOCK_SIZE, BatchSelection, EpisodeListQuery, EpisodeOrder, FirstPage, OrderStamp, PAGE_SIZE,
};
pub use sqlite_bridge::{
    SqlBridgeResult, SqlBridgeValue, SqlTableChange, SqliteBridge, WalCheckpointResult,
};
