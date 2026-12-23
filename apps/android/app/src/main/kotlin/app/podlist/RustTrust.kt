package app.podlist

import android.content.Context
import android.util.Log
import org.rustls.platformverifier.CertificateVerifier

/**
 * Lets Rust judge a server's certificate as the rest of the app does. Without it Rust knows only
 * the public authorities it was built with, and refuses a server with any other.
 */
internal object RustTrust {
    private var tried = false

    /** Call before Rust opens a Library: a browser keeps the trust it was made with. */
    @Synchronized fun prepare(context: Context) {
        if (tried) return
        tried = true
        try {
            CertificateVerifier.prepare()
            System.loadLibrary("podlist_core_ffi")
            start(context.applicationContext)
        } catch (error: LinkageError) { keepsBundledRoots(error) }
        catch (error: RuntimeException) { keepsBundledRoots(error) }
        catch (error: java.security.GeneralSecurityException) { keepsBundledRoots(error) }
    }

    private fun keepsBundledRoots(error: Throwable) {
        Log.w("PodList", "Rust can't use this Device's certificate authorities", error)
    }

    /** `packages/core-ffi/src/sync/android.rs` */
    private external fun start(context: Context)
}
