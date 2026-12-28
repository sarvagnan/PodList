use podlist_core::session::{OpenedRustSession, RustSession, SessionConfig};
use std::path::Path;

pub fn open_session(dir: &Path) -> OpenedRustSession {
    RustSession::open_with_config(SessionConfig {
        data_dir: Some(dir.to_owned()),
        muted: true,
        mcp_enabled: Some(false),
        cli_enabled: None,
        use_memory_secrets: true,
    })
}
