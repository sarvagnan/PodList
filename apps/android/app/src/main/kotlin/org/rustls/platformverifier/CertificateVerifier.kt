package org.rustls.platformverifier

import android.content.Context
import android.net.http.X509TrustManagerExtensions
import androidx.annotation.Keep
import java.security.KeyStore
import java.security.cert.CertificateException
import java.security.cert.CertificateFactory
import java.security.cert.X509Certificate
import javax.net.ssl.TrustManagerFactory
import javax.net.ssl.X509TrustManager

/** Rust reads both fields by name. */
@Keep
internal class VerificationResult(@JvmField val code: Int, @JvmField val message: String?)

/**
 * The Android half of the `rustls-platform-verifier` crate, which finds this class by name. Written
 * for version 0.7.1, which `packages/core-ffi/Cargo.toml` pins: compare the two before raising it.
 *
 * Don't replace it with the crate's own AAR. That passes `AndroidCAStore` to the trust manager,
 * which then ignores this app's network security policy: it trusts authorities the user added and
 * skips Certificate Transparency. Its manifest also forbids plain HTTP in the whole app, which
 * feeds and audio need.
 *
 * Rust checks the host name and the handshake's signature itself, after this.
 */
@Keep
internal object CertificateVerifier {
    // The codes of `VerifierStatus` in the crate.
    const val Ok = 0
    const val UnknownCert = 3
    const val InvalidEncoding = 5

    /** What `HttpsURLConnection` uses. Null means the app's own policy, and only null does. */
    private val appTrust by lazy {
        val factory = TrustManagerFactory.getInstance(TrustManagerFactory.getDefaultAlgorithm())
        factory.init(null as KeyStore?)
        X509TrustManagerExtensions(factory.trustManagers.filterIsInstance<X509TrustManager>().first())
    }

    /** Throws here, where the caller can still do without, rather than in a handshake. */
    fun prepare() { appTrust }

    /**
     * An exception refuses the certificate too. The trust manager looks at the clock and at the
     * permitted uses itself. There is no revocation check, as in the rest of the app.
     */
    @JvmStatic
    @Suppress("UNUSED_PARAMETER", "unused")
    fun verifyCertificateChain(
        context: Context, serverName: String, authType: String, allowedUses: Array<String>,
        ocspResponse: ByteArray?, time: Long, chain: Array<ByteArray>,
    ): VerificationResult = verify(chain) { appTrust.checkServerTrusted(it, authType, serverName) }

    internal fun verify(chain: Array<ByteArray>, check: (Array<X509Certificate>) -> Unit): VerificationResult {
        val certificates = try {
            val factory = CertificateFactory.getInstance("X.509")
            Array(chain.size) { factory.generateCertificate(chain[it].inputStream()) as X509Certificate }
        } catch (error: CertificateException) { return VerificationResult(InvalidEncoding, error.toString()) }
        return try {
            check(certificates)
            VerificationResult(Ok, null)
        } catch (error: CertificateException) { VerificationResult(UnknownCert, error.toString()) }
    }
}
