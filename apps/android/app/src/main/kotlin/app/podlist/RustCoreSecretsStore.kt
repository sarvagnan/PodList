package app.podlist

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import uniffi.podlist_core_ffi.CoreFfiException
import uniffi.podlist_core_ffi.CoreSecretsStore
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * Android Keystore-backed `CoreSecretsStore` callback for the portable Rust core (`CoreLibrary`).
 *
 * Encrypts per-account credentials using an AES-256-GCM key held inside `AndroidKeyStore` with
 * the account identifier bound as AAD, keeping device tokens out of SQLite databases and sync.
 */
internal class RustCoreSecretsStore(context: Context) : CoreSecretsStore {
    private val prefs = context.getSharedPreferences("podlist-core-secrets", Context.MODE_PRIVATE)
    private val alias = "PodList.core.secrets"

    @Synchronized
    private fun key(): SecretKey {
        val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (store.getKey(alias, null) as? SecretKey)?.let { return it }
        return KeyGenerator.getInstance("AES", "AndroidKeyStore").apply {
            init(
                KeyGenParameterSpec.Builder(
                    alias,
                    KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
                )
                    .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                    .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                    .build(),
            )
        }.generateKey()
    }

    @Synchronized
    override fun read(account: String): String? {
        val encoded = prefs.getString(account, null) ?: return null
        return try {
            val bytes = Base64.decode(encoded, Base64.NO_WRAP)
            if (bytes.size <= 12) return null
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(128, bytes, 0, 12))
            cipher.updateAAD(account.toByteArray(Charsets.UTF_8))
            String(cipher.doFinal(bytes, 12, bytes.size - 12), Charsets.UTF_8)
        } catch (error: Exception) {
            throw CoreFfiException.Message("Android Keystore read failed: ${error.message}")
        }
    }

    @Synchronized
    override fun write(account: String, secret: String) {
        try {
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.ENCRYPT_MODE, key())
            cipher.updateAAD(account.toByteArray(Charsets.UTF_8))
            check(cipher.iv.size == 12) { "Unexpected GCM IV size: ${cipher.iv.size}" }
            val encrypted = cipher.iv + cipher.doFinal(secret.toByteArray(Charsets.UTF_8))
            val saved = prefs.edit()
                .putString(account, Base64.encodeToString(encrypted, Base64.NO_WRAP))
                .commit()
            if (!saved) {
                throw IllegalStateException("SharedPreferences commit returned false")
            }
        } catch (error: CoreFfiException) {
            throw error
        } catch (error: Exception) {
            throw CoreFfiException.Message("Android Keystore write failed: ${error.message}")
        }
    }

    @Synchronized
    override fun delete(account: String) {
        try {
            val removed = prefs.edit().remove(account).commit()
            if (!removed) {
                throw IllegalStateException("SharedPreferences commit returned false")
            }
        } catch (error: Exception) {
            throw CoreFfiException.Message("Android Keystore delete failed: ${error.message}")
        }
    }
}
