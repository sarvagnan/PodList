//! Shared HTTPS trust policy for sync, pairing, feeds and media requests.
use ureq::tls::{RootCerts, TlsConfig};

pub(crate) fn tls_config() -> TlsConfig {
    // Android's platform verifier needs Java initialization in the host app.
    // Keep the bundled roots there until the JNI host provides that integration.
    let roots = if cfg!(target_os = "android") {
        RootCerts::WebPki
    } else {
        RootCerts::PlatformVerifier
    };
    TlsConfig::builder().root_certs(roots).build()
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
        #[cfg(target_os = "android")]
        assert!(matches!(tls.root_certs(), RootCerts::WebPki));
    }
}
