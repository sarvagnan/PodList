package app.podlist

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.os.ParcelFileDescriptor
import android.system.ErrnoException
import android.system.Os
import android.system.OsConstants
import app.podlist.data.ServerAddress
import java.io.IOException
import java.net.Inet6Address
import java.net.InetAddress
import java.net.URI
import java.net.UnknownHostException

/** Android keeps the app from the server until someone allows the local network. */
internal class LocalNetworkBlocked : IOException("Local network access is not allowed")

internal enum class Reach { Open, Blocked, NoRoute }

/**
 * From Android 17 an app needs a permission for the local network. What is local depends on the
 * network that leads to an address: the same private address can be blocked on Wi-Fi and open
 * through a VPN. So this looks the name up and asks Android, and never judges by the text.
 */
internal class LocalNetwork(
    val restricted: () -> Boolean,
    private val lookup: (String) -> List<InetAddress> = { InetAddress.getAllByName(it).toList() },
    // Not a reference to the function, which would load the library right away.
    private val reach: (InetAddress, Int) -> Reach = { address, port -> LocalNetworkSockets.reach(address, port) }
) {
    constructor(context: Context) : this(restricted = {
        Build.VERSION.SDK_INT >= 37 &&
            context.checkSelfPermission(Manifest.permission.ACCESS_LOCAL_NETWORK) != PackageManager.PERMISSION_GRANTED
    })

    /** Before connecting, one open address is enough. After a [failed] connection, it didn't help. */
    fun blocks(server: ServerAddress, failed: Boolean = false): Boolean {
        if (!restricted()) return false
        val uri = URI(server.origin)
        val port = if (uri.port != -1) uri.port else if (uri.scheme == "http") 80 else 443
        val addresses = try { lookup(uri.host) } catch (_: UnknownHostException) {
            // Android needs the permission to look these up on the local network as well.
            return uri.host.endsWith(".local")
        }
        val found = addresses.map { reach(it, port) }
        return Reach.Blocked in found && (failed || Reach.Open !in found)
    }
}

internal object LocalNetworkSockets {
    init { System.loadLibrary("podlist_network") }

    /** Whether local network protection, and nothing else, stopped what this socket sent. */
    private external fun blocked(socket: Int): Boolean

    /** Starts a connection without waiting for it. A blocked one never leaves the device. */
    fun reach(address: InetAddress, port: Int): Reach {
        val family = if (address is Inet6Address) OsConstants.AF_INET6 else OsConstants.AF_INET
        val socket = try { Os.socket(family, OsConstants.SOCK_STREAM or OsConstants.SOCK_NONBLOCK, 0) }
            catch (_: ErrnoException) { return Reach.NoRoute }
        try {
            val started = try { Os.connect(socket, address, port); true }
                catch (error: ErrnoException) { error.errno == OsConstants.EINPROGRESS }
            return when {
                ParcelFileDescriptor.dup(socket).use { blocked(it.fd) } -> Reach.Blocked
                started -> Reach.Open
                else -> Reach.NoRoute
            }
        } finally { Os.close(socket) }
    }
}
