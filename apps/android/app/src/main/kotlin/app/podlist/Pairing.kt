package app.podlist

import android.content.Context
import android.net.Uri
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import app.podlist.data.HttpFailure
import app.podlist.data.HttpTransport
import app.podlist.data.ServerAddress
import org.json.JSONObject
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/** Device credentials stay out of Library databases, connection drafts and sync. */
internal class Pairing(context: Context) {
    private val prefs = context.getSharedPreferences("server-devices", Context.MODE_PRIVATE)
    private val cache = mutableMapOf<String, JSONObject>()
    private val alias = "PodList.server"
    @Synchronized private fun key(): SecretKey {
        val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (store.getKey(alias, null) as? SecretKey)?.let { return it }
        return KeyGenerator.getInstance("AES", "AndroidKeyStore").apply {
            init(KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM).setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).build())
        }.generateKey()
    }
    @Synchronized private fun session(origin: String): JSONObject? {
        cache[origin]?.let { return it }
        val value = prefs.getString(origin, null) ?: return null
        return runCatching {
            val bytes = Base64.decode(value, Base64.NO_WRAP)
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(128, bytes, 0, 12))
            cipher.updateAAD(origin.toByteArray())
            JSONObject(String(cipher.doFinal(bytes, 12, bytes.size - 12), Charsets.UTF_8)).also { cache[origin] = it }
        }.getOrNull()
    }
    fun token(origin: String) = session(origin)?.getString("token")
    @Synchronized private fun save(origin: String, result: JSONObject) {
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, key())
        cipher.updateAAD(origin.toByteArray())
        check(cipher.iv.size == 12)
        val encrypted = cipher.iv + cipher.doFinal(result.toString().toByteArray())
        check(prefs.edit().putString(origin, Base64.encodeToString(encrypted, Base64.NO_WRAP)).commit())
        cache[origin] = result
    }
    fun pair(address: ServerAddress, input: String) {
        val origin = address.origin
        var code = input.trim()
        var expected = session(origin)?.getString("serverId")
        if (code.contains("://")) {
            val link = Uri.parse(code)
            require(link.path == "/devices" && link.query == null && "${link.scheme}://${link.authority}" == origin)
            val fields = Uri.parse("https://localhost/?" + link.encodedFragment)
            val server = requireNotNull(fields.getQueryParameter("server"))
            if (expected != null && expected != server) throw HttpFailure(409)
            expected = server
            code = requireNotNull(fields.getQueryParameter("pair"))
        }
        val body = JSONObject().put("action", "pair").put("name", "PodList on Android")
            .put("code", code).put("native", true).put("serverId", expected)
        val result = JSONObject(HttpTransport(address).request("POST", "/api/access", body.toString()))
        val id = result.getString("serverId")
        if (expected != null && expected != id) throw HttpFailure(409)
        require(result.getString("token").isNotBlank())
        save(origin, result)
    }
    fun panel(address: ServerAddress): String {
        val response = HttpTransport(address).request("POST", "/api/access", """{"action":"panel"}""")
        return address.origin + "/devices#manage=" + Uri.encode(JSONObject(response).getString("ticket"))
    }
}
