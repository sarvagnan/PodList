package app.podlist.data

import app.podlist.domain.*
import org.junit.jupiter.api.Test
import kotlin.test.*
import kotlin.coroutines.*

class ReversibleEditsTest {
    @Test fun `Undo Rewind preserves requeues original successors and marks even on another clearing Playlist`() {
        LocalDatabase(":memory:").use { db ->
            val initial = db.ensureState()
            db.setMeta("serverProtocolVersion", "14")
            val id = initial.activePlaylistId
            db.recordAll(listOf(Change.AddEntry(id, "a", Placement.Last), Change.AddEntry(id, "b", Placement.Last),
                Change.CreatePlaylist("other", "Other", true), Change.ReportPosition(id, "a", 10.0, 100)), 100)
            db.record(Change.MarkPlayed("a", PlayedSource.Playback(id)), 200)
            db.recordAll(listOf(Change.AddEntry(id, "a", Placement.Last), Change.AddEntry("other", "a", Placement.Last),
                Change.ReportPosition("other", "a", 30.0, 300)), 300)
            val before = db.loadState()
            val undo = assertNotNull(db.reversibleRewind(Change.Rewind(id, 100), 400))
            db.record(Change.SetStar("a", true), 450)
            db.undoRewind(undo, 86_400_000)
            val restored = db.loadState()
            assertTrue(restored.episodeStates.getValue("a").starred)
            assertEquals(Played(200, PlayedSource.Playback(id)), restored.episodeStates.getValue("a").played)
            assertEquals("b", restored.playlists.first().history.single().followingId())
            for ((was, now) in before.playlists.zip(restored.playlists)) {
                assertEquals(was.history, now.history)
                assertEquals(was.cursor, now.cursor)
                assertEquals(was.entries.map { it.episodeId to it.position }, now.entries.map { it.episodeId to it.position })
            }
            assertEquals(restored, StateRules.replay(initial, db.outbox()).state)
        }
    }

    @Test fun `Undo Rewind keeps newer progress on an untouched Entry`() {
        LocalDatabase(":memory:").use { db ->
            val id = db.ensureState().activePlaylistId
            db.recordAll(listOf(Change.AddEntry(id, "a", Placement.Last), Change.AddEntry(id, "b", Placement.Last)), 1)
            db.record(Change.ReportPosition(id, "a", 5.0, 2), 2)
            db.record(Change.ReportPosition(id, "a", 20.0, 3), 3)
            val undo = assertNotNull(db.reversibleRewind(Change.Rewind(id, 2), 4))
            assertEquals(5.0, db.loadState().playlists.single().entries.first().position)
            db.record(Change.ReportPosition(id, "b", 40.0, 5), 5)
            db.undoRewind(undo, 6)
            assertEquals(listOf(20.0, 40.0), db.loadState().playlists.single().entries.map { it.position })
        }
    }

    @Test fun `Undo Rewind refuses a later finish before writing anything`() {
        LocalDatabase(":memory:").use { db ->
            val id = db.ensureState().activePlaylistId
            db.record(Change.AddEntry(id, "a", Placement.Last), 1)
            db.record(Change.ReportPosition(id, "a", 5.0, 2), 2)
            val finish = Change.MarkPlayed("a", PlayedSource.Playback(id))
            db.record(finish, 3)
            val undo = assertNotNull(db.reversibleRewind(Change.Rewind(id, 2), 4))
            db.record(finish, 5)
            val current = db.loadState()
            val pending = db.outbox()
            assertFailsWith<IllegalStateException> { db.undoRewind(undo, 6) }
            assertEquals(current, db.loadState())
            assertEquals(pending, db.outbox())
        }
    }

    @Test fun `Undo Unplayed cannot clear a later addition to another Playlist`() {
        LocalDatabase(":memory:").use { db ->
            val id = db.ensureState().activePlaylistId
            db.recordAll(listOf(Change.SetClearOnPlayed(id, false), Change.AddEntry(id, "a", Placement.Last),
                Change.CreatePlaylist("other", "Other", true)), 1)
            db.record(Change.MarkPlayed("a", PlayedSource.Playback(id)), 2)
            val undo = db.reversibleEdit(listOf(Change.MarkUnplayed("a")), 3)
            db.record(Change.AddEntry("other", "a", Placement.Last), 4)
            val current = db.loadState()
            val pending = db.outbox()
            assertFailsWith<IllegalStateException> { db.reversibleEdit(undo, 5) }
            assertEquals(current, db.loadState())
            assertEquals(pending, db.outbox())
        }
    }

    @Test fun `Undo Unplayed restores an existing finish once with its original time across Redo`() {
        LocalDatabase(":memory:").use { db ->
            val initial = db.ensureState()
            db.setMeta("serverProtocolVersion", "14")
            val id = initial.activePlaylistId
            db.record(Change.SetClearOnPlayed(id, false), 1)
            db.record(Change.AddEntry(id, "a", Placement.Last), 2)
            db.record(Change.MarkPlayed("a", PlayedSource.Playback(id)), 3)
            val before = db.loadState()
            val undo = db.reversibleEdit(listOf(Change.MarkUnplayed("a")), 4)
            val redo = db.reversibleEdit(undo, 5)
            fun verify() {
                val now = db.loadState()
                assertEquals(before.episodeStates, now.episodeStates)
                assertEquals(before.playlists.single().history, now.playlists.single().history)
                assertNull(now.playlists.single().cursor)
                assertEquals(listOf("a"), now.playlists.single().entries.map { it.episodeId })
                assertEquals(now, StateRules.replay(initial, db.outbox()).state)
            }
            verify()
            val again = db.reversibleEdit(redo, 6)
            assertNull(db.loadState().episodeStates["a"]?.played)
            db.reversibleEdit(again, 7)
            verify()
        }
    }

    @Test fun `speed edits preserve pending overrides and the latest tap wins`() {
        LocalDatabase(":memory:").use { db ->
            db.ensureState()
            val original = PlaybackSettingsOverride(skipOutro = 12.0)
            db.upsertLibrary(listOf(Subscription("show", "https://example.org/feed", "Show",
                null, null, null, 1, null, 0.9, original)), emptyList())
            val pending = original.copy(skipIntro = 8.0)
            db.record(Change.SetSubscriptionOverrides("show", pending, null), 2)
            db.reversibleSpeedEdit(null, 2.0, 3)
            db.reversibleSpeedEdit(null, 1.0, 4)
            assertEquals(1.0, db.loadState().playbackSettings.speed)
            db.reversibleSpeedEdit("show", 1.75, 5)
            val beforeReset = db.pendingSubscriptionOverrides().last()
            assertEquals(pending.copy(speed = 1.75), beforeReset.playbackSettings)
            assertNull(beforeReset.playedThreshold)
            val writes = db.outbox().size
            assertTrue(db.reversibleSpeedEdit("show", 1.75, 6).second.isEmpty())
            assertEquals(writes, db.outbox().size)
            val undo = db.reversibleSpeedEdit("show", null, 7).second
            assertEquals(pending, db.pendingSubscriptionOverrides().last().playbackSettings)
            db.reversibleEdit(undo, 8)
            assertEquals(beforeReset, db.pendingSubscriptionOverrides().last())
        }
    }

    @Test fun `audio edits from one rendered frame survive two undos and redos`() {
        for (id in listOf(null, "show")) LocalDatabase(":memory:").use { db ->
            db.ensureState()
            db.setMeta("serverProtocolVersion", "12")
            fun current() = (db.loadState().audioSettings ?: AudioSettings.Empty).choices(id)
            val normalize = { choices: AudioChoices -> choices.copy(normalizeVolume = true) }
            val mono = { choices: AudioChoices -> choices.copy(monoAudio = true) }
            val first = db.reversibleAudioEdit(id, 1, normalize).second
            val second = db.reversibleAudioEdit(id, 2, mono).second
            val both = AudioChoices(normalizeVolume = true, monoAudio = true)
            assertEquals(both, current())
            val writes = db.outbox().size
            assertTrue(db.reversibleAudioEdit(id, 3, mono).second.isEmpty())
            assertEquals(writes, db.outbox().size)
            val redoSecond = db.reversibleEdit(second, 3)
            assertEquals(AudioChoices(normalizeVolume = true), current())
            val redoFirst = db.reversibleEdit(first, 4)
            assertEquals(AudioChoices(), current())
            db.reversibleEdit(redoFirst, 5)
            db.reversibleEdit(redoSecond, 6)
            assertEquals(both, current())
        }
    }

    private fun runImmediate(block: suspend () -> Unit) {
        var outcome: Result<Unit>? = null
        block.startCoroutine(object : Continuation<Unit> {
            override val context = EmptyCoroutineContext
            override fun resumeWith(result: Result<Unit>) { outcome = result }
        })
        checkNotNull(outcome).getOrThrow()
    }

    @Test fun `explicit View rename and live Mentions burst each undo and redo as one durable edit`() {
        LocalDatabase(":memory:").use { db ->
            db.ensureState()
            var view = View("v", "Original", ViewFilter(), ViewSort.PublishedDesc, null)
            db.record(Change.SaveView(view), 1)
            val history = EditHistory<List<Change>>()
            var at = 2L
            val beforeRename = db.outbox().size
            view = view.copy(name = "Commute")
            history.record(db.reversibleEdit(listOf(Change.SaveView(view)), at++))
            assertEquals(beforeRename + 1, db.outbox().size)
            for (text in listOf("s", "spa", "space")) {
                view = view.copy(filter = view.filter.copy(text = text))
                history.record(db.reversibleEdit(listOf(Change.SaveView(view)), at++), "mentions")
            }
            runImmediate { history.reverse { db.reversibleEdit(it, at++) } }
            assertEquals("Commute", db.loadState().views.single().name)
            assertNull(db.loadState().views.single().filter.text)
            runImmediate { history.reverse { db.reversibleEdit(it, at++) } }
            assertEquals("Original", db.loadState().views.single().name)
            assertNull(history.undo)
            runImmediate { history.reverse(redo = true) { db.reversibleEdit(it, at++) } }
            runImmediate { history.reverse(redo = true) { db.reversibleEdit(it, at++) } }
            assertEquals(view, db.loadState().views.single())
        }
    }

    @Test fun `accepting untouched new View persists it once while an abandoned draft leaves no operations`() {
        LocalDatabase(":memory:").use { db ->
            db.ensureState()
            val draft = View("new", "New View", ViewFilter(), ViewSort.PublishedDesc, null)
            assertTrue(db.outbox().isEmpty())
            assertTrue(db.loadState().views.none { it.id == draft.id })
            val edit = assertNotNull(ViewEdits.accepted(draft, draft, exists = false))
            val undo = db.reversibleEdit(listOf(edit), 1)
            assertEquals(listOf(draft), db.loadState().views)
            assertNull(ViewEdits.accepted(draft, draft, exists = true))
            assertEquals(1, db.outbox().size)
            val redo = db.reversibleEdit(undo, 2)
            assertTrue(db.loadState().views.isEmpty())
            db.reversibleEdit(redo, 3)
            assertEquals(listOf(draft), db.loadState().views)
        }
    }

    @Test fun `reversal captures current State and preserves unrelated edits through repeated traversal`() {
        LocalDatabase(":memory:").use { db ->
            db.ensureState()
            val id = db.loadState().activePlaylistId
            db.recordAll(listOf(Change.AddEntry(id, "a", Placement.Last), Change.AddEntry(id, "b", Placement.Last)), 1)
            val undo = db.reversibleEdit(listOf(Change.RemoveEntry(id, "a"), Change.SetStar("b", true)), 2)
            db.record(Change.AddEntry(id, "later", Placement.Last), 3)
            val redo = db.reversibleEdit(undo, 4)
            assertEquals(listOf("a", "b", "later"), db.loadState().playlists.first().entries.map { it.episodeId })
            assertFalse(db.loadState().episodeStates["b"]?.starred == true)
            val undoAgain = db.reversibleEdit(redo, 5)
            assertEquals(listOf("b", "later"), db.loadState().playlists.first().entries.map { it.episodeId })
            assertTrue(db.loadState().episodeStates["b"]!!.starred)
            db.reversibleEdit(undoAgain, 6)
            assertEquals(listOf("a", "b", "later"), db.loadState().playlists.first().entries.map { it.episodeId })
        }
    }

    @Test fun `failed reversal transaction retains earlier State and operations`() {
        LocalDatabase(":memory:").use { db ->
            db.ensureState()
            val before = db.loadState()
            assertFails { db.reversibleEdit(listOf(Change.SetStar("e", true), Change.SetSubscriptionOverrides("missing", PlaybackSettingsOverride(), null)), 1) }
            assertEquals(before, db.loadState())
            assertTrue(db.outbox().isEmpty())
        }
    }
}
