package app.podlist

import app.podlist.data.ServerAddress
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.net.InetAddress
import java.net.UnknownHostException

private val home = InetAddress.getByAddress(byteArrayOf(192.toByte(), 168.toByte(), 1, 20))
private val home6 = InetAddress.getByName("fd00::20")
private val public = InetAddress.getByName("2001:db8::20")

/** When Android's own answer means that someone has to allow the local network. */
class LocalNetworkTest {
    private val asked = mutableListOf<Pair<InetAddress, Int>>()
    private fun network(vararg found: Pair<InetAddress, Reach>, restricted: Boolean = true) = LocalNetwork({ restricted },
        { found.map { it.first } }, { address, port -> asked += address to port; found.toMap().getValue(address) })
    private fun server(origin: String) = ServerAddress.parse(origin, debug = true)

    @Test fun aBlockedAddressNeedsThePermission() {
        assertTrue(network(home to Reach.Blocked).blocks(server("https://podlist.example")))
        assertEquals(listOf(home to 443), asked)
    }

    @Test fun thePortIsTheServers() {
        network(home to Reach.Blocked).blocks(server("https://192.168.1.20:8443"))
        network(home to Reach.Blocked).blocks(server("http://10.0.2.2"))
        assertEquals(listOf(8443, 80), asked.map { it.second })
    }

    @Test fun theSamePrivateAddressIsFreeThroughAVpn() {
        assertFalse(network(home to Reach.Open).blocks(server("https://192.168.1.20")))
        assertFalse(network(home to Reach.Open).blocks(server("https://192.168.1.20"), failed = true))
    }

    @Test fun nothingIsLookedUpWithoutARestriction() {
        val network = LocalNetwork({ false }, { error("Looked up $it") }, { _, _ -> error("Connected") })
        assertFalse(network.blocks(server("https://podlist.local")))
        assertFalse(network.blocks(server("https://192.168.1.20"), failed = true))
    }

    @Test fun oneOpenAddressIsEnoughUntilItFails() {
        val network = network(public to Reach.Open, home to Reach.Blocked)
        assertFalse(network.blocks(server("https://podlist.example")))
        assertTrue(network.blocks(server("https://podlist.example"), failed = true))
    }

    @Test fun anAddressWithoutARouteDoesNotCount() {
        assertTrue(network(home6 to Reach.NoRoute, home to Reach.Blocked).blocks(server("https://podlist.example")))
        assertFalse(network(home6 to Reach.NoRoute).blocks(server("https://podlist.example"), failed = true))
    }

    @Test fun onlyALocalNameNeedsThePermissionToBeFound() {
        val network = LocalNetwork({ true }, { throw UnknownHostException(it) }, { _, _ -> error("Connected") })
        assertTrue(network.blocks(server("https://podlist.local")))
        assertFalse(network.blocks(server("https://podlist.example"), failed = true))
    }
}
