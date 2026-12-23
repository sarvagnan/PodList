package org.rustls.platformverifier

import android.content.Context
import java.lang.reflect.Modifier
import java.security.cert.CertificateException
import java.util.Base64
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

/** Whether the app's policy accepts a certificate only shows on a device: the JVM has no such policy. */
class CertificateVerifierTest {
    /** Self-signed for podlist.example.test. Its key was thrown away. */
    private val certificate = Base64.getDecoder().decode(
        "MIIBljCCATugAwIBAgIUMNb+lU4qSqDvYNMvOyo9StdyJgUwCgYIKoZIzj0EAwIwHzEdMBsGA1UEAwwUcG9kbGlzdC5leGFtcGxl" +
        "LnRlc3QwIBcNMjYxMjIzMDQxMjA4WhgPMjEyNjExMjkwNDEyMDhaMB8xHTAbBgNVBAMMFHBvZGxpc3QuZXhhbXBsZS50ZXN0MFkw" +
        "EwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEdcD4GCpBAMVppm1dT8oPkwzFF6mIKpcGzxF+GvN2GBfw9lwclkM7Cq9UQEIZ2Vr0bUjl" +
        "KHDIJX24gFN7vnEtlaNTMFEwHQYDVR0OBBYEFCnSVtg78dbk+34wmDdi1j2jm+oRMA8GA1UdEwEB/wQFMAMBAf8wHwYDVR0RBBgw" +
        "FoIUcG9kbGlzdC5leGFtcGxlLnRlc3QwCgYIKoZIzj0EAwIDSQAwRgIhAIP8RpcdPW1umqz9JBXLbpYMEQbBbA3WwwQooZnceE0x" +
        "AiEAl3hwEJWsf8w9UYiu4b8BGnjspdrJGmyMUYz6rM6JQ9U=")

    @Test fun `Rust finds the method and fields it looks up by name`() {
        val method = CertificateVerifier::class.java.getDeclaredMethod("verifyCertificateChain",
            Context::class.java, String::class.java, String::class.java, Array<String>::class.java,
            ByteArray::class.java, Long::class.javaPrimitiveType, Array<ByteArray>::class.java)
        assertTrue(Modifier.isStatic(method.modifiers))
        assertEquals("org.rustls.platformverifier.VerificationResult", method.returnType.name)
        assertEquals(Int::class.javaPrimitiveType, method.returnType.getDeclaredField("code").type)
        assertEquals(String::class.java, method.returnType.getDeclaredField("message").type)
    }

    @Test fun `the trust manager gets the server's chain in order and decides`() {
        val accepted = CertificateVerifier.verify(arrayOf(certificate, certificate)) { chain ->
            assertEquals(2, chain.size)
            chain.forEach { assertArrayEquals(certificate, it.encoded) }
        }
        assertEquals(CertificateVerifier.Ok, accepted.code)

        val refused = CertificateVerifier.verify(arrayOf(certificate)) { throw CertificateException("no anchor") }
        assertEquals(CertificateVerifier.UnknownCert, refused.code)
        // Rust panics without a message here.
        assertTrue(refused.message.orEmpty().contains("no anchor"))
    }

    @Test fun `nothing unreadable or unexpected is accepted`() {
        val garbled = CertificateVerifier.verify(arrayOf(byteArrayOf(1, 2, 3))) { error("asked about a garbled chain") }
        assertEquals(CertificateVerifier.InvalidEncoding, garbled.code)
        assertThrows(IllegalStateException::class.java) {
            CertificateVerifier.verify(arrayOf(certificate)) { error("broken") }
        }
    }
}
