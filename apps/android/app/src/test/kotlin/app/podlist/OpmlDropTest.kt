package app.podlist

import android.content.ClipData
import android.net.Uri
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class OpmlDropTest {
    @Test fun acceptsOnlyOneReadableFileReference() {
        val uri = Uri.parse("content://documents/subscriptions.opml")
        val clip = ClipData.newRawUri("Subscriptions", uri)
        assertEquals(uri, clip.opmlDropUri())
        clip.addItem(ClipData.Item(uri))
        assertNull(clip.opmlDropUri())
        assertNull(ClipData.newPlainText("Text", "A podcast").opmlDropUri())
        assertNull(ClipData.newRawUri("URL", Uri.parse("https://example.org/file.opml")).opmlDropUri())
        assertNull(ClipData.newRawUri("Invalid", Uri.parse("content:///file.opml")).opmlDropUri())
        assertNull(null.opmlDropUri())
    }
}
