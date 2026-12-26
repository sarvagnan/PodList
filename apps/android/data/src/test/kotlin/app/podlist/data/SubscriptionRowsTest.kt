package app.podlist.data

import app.podlist.domain.Change
import app.podlist.domain.PlaybackSettingsOverride
import app.podlist.domain.ProtocolJson
import java.nio.file.Path
import kotlin.test.*
import kotlinx.serialization.encodeToString
import org.junit.jupiter.api.io.TempDir

class SubscriptionRowsTest {
    @TempDir lateinit var directory: Path

    private val path get() = directory.resolve("library.sqlite").toString()

    private fun LocalDatabase.seed() {
        ensureState()
        setMeta("serverProtocolVersion", "12")
        execute("""INSERT INTO subscription(id, feed_url, title, subscribed_at, unsubscribed_at)
            VALUES ('b', 'feed-b', 'same', 1, NULL), ('a', 'feed-a', 'Same', 1, 2), ('c', 'feed-c', 'Alpha', 1, NULL)""")
        execute("""INSERT INTO episode(id, subscription_id, guid, title, description, published, audio_url)
            VALUES ('1', 'b', 'one', 'One', '', 1, ''), ('2', 'b', 'two', 'Two', '', 2, '')""")
        execute("INSERT INTO feed_state(subscription_id, checked_at, failures) VALUES ('b', 55, 2)")
        setMeta("feedRefreshed:b", "42")
        record(Change.SetSubscriptionOverrides("b", PlaybackSettingsOverride(speed = 1.5), 20.0), 1)
    }

    private fun LocalDatabase.counts() = subscriptionRows().map { it["episode_count"] as Long }

    private fun LocalDatabase.plan() = query("EXPLAIN QUERY PLAN ${subscriptionRowsSql()}")
        .joinToString("\n") { it["detail"].toString() }

    private class Rollback : RuntimeException()

    private fun LocalDatabase.rolledBack(block: LocalDatabase.() -> Unit) {
        assertFailsWith<Rollback> {
            transaction {
                block()
                throw Rollback()
            }
        }
    }

    @Test fun `counts survive interruption before Rust migrates and a later return to Kotlin`() {
        val before = LocalDatabase(path).use { db ->
            db.seed()
            val rows = db.subscriptionRows()
            assertEquals(listOf("c", "a", "b"), rows.map { it["id"] })
            assertEquals(listOf(0L, 0L, 2L), db.counts())
            val b = rows.last()
            assertEquals(42L, b["refreshed_at"])
            assertEquals(55L, b["refresh_checked_at"])
            assertEquals(2L, b["refresh_failures"])
            assertEquals(20.0, b["played_threshold"])
            assertEquals(ProtocolJson.encodeToString(PlaybackSettingsOverride(speed = 1.5)), b["playback_settings"])
            assertTrue(db.prepareForPortableLibrary())
            rows
        }
        // Process stopped between lending the Library and Rust's first open.
        LocalDatabase(path).use { db ->
            assertEquals(Writer.Rust, db.owner())
            assertEquals(before, db.subscriptionRows())
            assertNotNull(PortableLibrary.attach(db, origin = null, keep = true))
            assertEquals(before, db.subscriptionRows())
            val plan = db.plan()
            assertContains(plan, "SEARCH ec USING PRIMARY KEY")
            assertFalse(plan.contains("SCAN episode"))
            db.execute("UPDATE feed_poll SET failures = 3 WHERE subscription_id = 'b'")
            assertEquals(3L, db.subscriptionRows().last()["refresh_failures"])
        }
        LocalDatabase(path).use { db ->
            db.returnFromPortableLibrary()
            assertEquals(Writer.Kotlin, db.owner())
            assertContains(db.plan(), "SEARCH ec USING PRIMARY KEY")
            db.execute("DELETE FROM episode WHERE id = '1'")
            assertEquals(listOf(0L, 0L, 1L), db.counts())
        }
    }

    @Test fun `totals follow inserts moves deletes and rollback`() {
        LocalDatabase(path).use { db ->
            db.seed()
            assertNotNull(PortableLibrary.attach(db, origin = null, keep = true))
            db.rolledBack {
                execute("""INSERT INTO episode(id, subscription_id, guid, title, description, published, audio_url)
                    VALUES ('3', 'a', 'three', 'Three', '', 3, '')""")
                assertEquals(listOf(0L, 1L, 2L), counts())
                execute("UPDATE episode SET subscription_id = 'c' WHERE id = '3'")
                assertEquals(listOf(1L, 0L, 2L), counts())
                execute("DELETE FROM episode")
                assertEquals(listOf(0L, 0L, 0L), counts())
            }
            assertEquals(listOf(0L, 0L, 2L), db.counts())
        }
    }

    @Test fun `incomplete totals never replace the catalogue count`() {
        LocalDatabase(path).use { db ->
            db.seed()
            assertNotNull(PortableLibrary.attach(db, origin = null, keep = true))
            for (damage in listOf(
                "DELETE FROM _podlist_migrations WHERE scope = 'portable' AND id = 7",
                "DROP TRIGGER episode_total_insert",
                "DROP TABLE episode_totals",
            )) {
                db.rolledBack {
                    execute("DELETE FROM episode_totals")
                    execute(damage)
                    assertEquals(listOf(0L, 0L, 2L), counts(), damage)
                }
                assertContains(db.plan(), "SEARCH ec USING PRIMARY KEY")
                assertEquals(listOf(0L, 0L, 2L), db.counts())
            }
        }
    }
}
