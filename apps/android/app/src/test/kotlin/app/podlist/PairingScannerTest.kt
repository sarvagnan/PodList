package app.podlist

import android.Manifest
import android.app.Application
import androidx.compose.material3.Text
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.test.core.app.ApplicationProvider
import java.nio.ByteBuffer
import javax.imageio.ImageIO
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf

private const val origin = "https://podlist.example.test"
private const val serverId = "11223344-5566-4abc-8123-01234567abcd"
private const val invite = "$origin/devices#pair=23AB-456C-789D&server=$serverId"

class PairingDecoderTest {
    @Test fun readsDevicePageQrAtEveryOrientationAndHandlesPaddedCameraRows() {
        // Synthetic invitation rendered by the server's qrcode-generator with M correction and cell size 6.
        val image = ImageIO.read(checkNotNull(javaClass.getResourceAsStream("/pairing.gif")))
        val decoder = PairingDecoder()
        val side = image.width
        val stride = side + 24
        val frame = ByteBuffer.allocate(side * stride)
        assertNull(decoder.decode(frame, side, side, stride))
        for (turn in 0..3) {
            for (y in 0 until side) for (x in 0 until side) {
                val index = when (turn) {
                    0 -> y * stride + x
                    1 -> x * stride + side - 1 - y
                    2 -> (side - 1 - y) * stride + side - 1 - x
                    else -> (side - 1 - x) * stride + y
                }
                frame.put(index, image.getRGB(x, y).toByte())
            }
            frame.rewind()
            val result = decoder.decode(frame, side, side, stride)
            assertEquals(invite, result)
            val link = requireNotNull(PairingLink.parse(requireNotNull(result)))
            assertEquals(origin, link.origin)
            assertEquals(serverId, link.serverId)
            assertEquals("23AB-456C-789D", link.code)
        }
    }

    @Test fun acceptsOnlyPodListInvitations() {
        for (invalid in listOf(
            "hello", "javascript:alert(1)", origin, invite.replace("https:", "http:"),
            invite.replace("podlist.", "owner@podlist."), invite.replace("/devices", "/other"),
            invite.replace("#", "?next=elsewhere#"), invite.replace(serverId, "other"),
            invite.replace("23AB", "123"), invite.substringBefore("&"), invite + "&pair=bad",
            "$origin/devices#manage=secret", "A".repeat(2048)
        )) assertNull(PairingLink.parse(invalid))
    }
}

@RunWith(RobolectricTestRunner::class)
class PairingScannerTest {
    @get:Rule val compose = createComposeRule()

    @Test fun scannerNeverConnectsBeforeConfirmationAndCancelDiscardsTheScan() {
        shadowOf(ApplicationProvider.getApplicationContext<Application>()).grantPermissions(Manifest.permission.CAMERA)
        var capture: ((String?) -> Unit)? = null
        var connection: Pair<String,String>? = null
        compose.setContent {
            ScanPairingCode(enabled = true, camera = { _, callback ->
                capture = callback
                Text("Camera preview")
            }) { address, raw -> connection = address to raw }
        }
        fun scan(value: String?) {
            compose.onNodeWithText("Scan QR code").performClick()
            compose.onNodeWithText("Camera preview").assertIsDisplayed()
            compose.runOnIdle { checkNotNull(capture)(value) }
            compose.onNodeWithText("Camera preview").assertDoesNotExist()
        }
        scan(null)
        compose.onNodeWithText("Camera unavailable", substring = true).assertIsDisplayed()
        scan("https://example.org/")
        compose.onNodeWithText("This is not a PodList invitation", substring = true).assertIsDisplayed()
        scan(invite)
        compose.onNodeWithText(origin).assertIsDisplayed()
        compose.onNodeWithText("23AB", substring = true).assertDoesNotExist()
        compose.onNodeWithText("Cancel").performClick()
        compose.onNodeWithText(origin).assertDoesNotExist()
        assertNull(connection)
        scan(invite)
        assertNull(connection)
        compose.onNodeWithText("Connect").performClick()
        compose.runOnIdle { assertEquals(origin to invite, connection) }
    }
}
