package app.podlist.data

import app.podlist.domain.*
import org.junit.jupiter.api.Test
import kotlin.test.*

class InterruptedRenameTest {
    private val view = View("v", "Old View", ViewFilter(), ViewSort.PublishedDesc, null)

    @Test fun `committed name cleans up matching submitted leftovers but keeps unopened and newer drafts`() {
        LocalDatabase(":memory:").use { db ->
            db.ensureState()
            db.record(Change.CreatePlaylist("p", "New", false), 1)
            db.record(Change.SaveView(view.copy(name = "New View")), 2)
            val drafts = FormDraftStore(db)
            for ((key, name) in mapOf("playlist:p/rename" to "New", "view-rename:v/name" to "New View")) {
                drafts.put(key, " $name ")
                assertEquals(" $name ", drafts.load()[key]) // Opening Rename alone must stay open.
                drafts.put("$key/submitted", " $name ")
                assertNull(drafts.load()[key])
                assertNull(drafts.load()["$key/submitted"])
                drafts.put(key, "Newer typing")
                drafts.put("$key/submitted", name)
                assertEquals("Newer typing", drafts.load()[key])
            }
        }
    }

    @Test fun `late duplicate check retains submitted draft without recording a rename`() {
        LocalDatabase(":memory:").use { db ->
            db.ensureState()
            db.record(Change.CreatePlaylist("p", "Old", false), 1)
            val drafts = FormDraftStore(db)
            drafts.put("playlist:p/rename", " New ")
            drafts.put("playlist:p/rename/submitted", " New ")
            db.record(Change.CreatePlaylist("other", "NEW", false), 2)
            val before = db.outbox()
            assertEquals(Names.Problem.Duplicate, db.reversibleNamedPlaylist("p", "New", 3).problem)
            assertEquals(before, db.outbox())
            assertEquals(" New ", drafts.load()["playlist:p/rename"])
        }
    }
}
