//! `app.podlist.RustTrust`: gives certificate checks the JVM and the app's class loader.
//! Not UniFFI, which can pass neither.

use jni::EnvUnowned;
use jni::errors::{Error, ThrowRuntimeExAndDefault};
use jni::objects::JObject;

/// Throws if it fails. HTTPS then keeps the bundled roots.
#[unsafe(no_mangle)]
pub extern "system" fn Java_app_podlist_RustTrust_start<'local>(
    mut env: EnvUnowned<'local>,
    _this: JObject<'local>,
    context: JObject<'local>,
) {
    env.with_env(|env| -> Result<(), Error> {
        rustls_platform_verifier::android::init_with_env(env, context)?;
        podlist_core::http::android_verifier_is_ready();
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}
