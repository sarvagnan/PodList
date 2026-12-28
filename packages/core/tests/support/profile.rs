use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

pub fn profile_dir(dir: &Path, origin: &str) -> PathBuf {
    let hash = format!("{:x}", Sha256::digest(origin.as_bytes()));
    dir.join(format!("server-{}", &hash[..16]))
}
