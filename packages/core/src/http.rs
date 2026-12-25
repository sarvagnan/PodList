//! Shared HTTPS trust policy for sync, pairing, feeds and media requests.
use std::sync::atomic::{AtomicBool, Ordering};
use ureq::tls::{RootCerts, TlsConfig};

static ANDROID_VERIFIER_READY: AtomicBool = AtomicBool::new(false);

/// Call on Android once `rustls_platform_verifier` is initialized, which needs the JVM. It panics
/// in a handshake otherwise. Clients made earlier keep the bundled roots.
pub fn android_verifier_is_ready() {
    ANDROID_VERIFIER_READY.store(true, Ordering::Release);
}

pub(crate) fn tls_config() -> TlsConfig {
    TlsConfig::builder().root_certs(root_certs()).build()
}

/// What to trust. The live connection goes by this too.
pub(crate) fn root_certs() -> RootCerts {
    let ready = ANDROID_VERIFIER_READY.load(Ordering::Acquire);
    roots(cfg!(target_os = "android"), ready)
}

fn roots(android: bool, verifier_ready: bool) -> RootCerts {
    if android && !verifier_ready {
        RootCerts::WebPki
    } else {
        RootCerts::PlatformVerifier
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn use_platform_trust_without_disabling_verification() {
        let tls = tls_config();
        assert!(!tls.disable_verification());
        #[cfg(not(target_os = "android"))]
        assert!(matches!(tls.root_certs(), RootCerts::PlatformVerifier));
    }

    #[test]
    fn android_keeps_the_bundled_roots_until_its_verifier_is_ready() {
        assert!(matches!(roots(true, false), RootCerts::WebPki));
        assert!(matches!(roots(true, true), RootCerts::PlatformVerifier));
        assert!(matches!(roots(false, false), RootCerts::PlatformVerifier));
    }
}
