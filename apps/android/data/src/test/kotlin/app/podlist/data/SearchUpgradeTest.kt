package app.podlist.data

import app.podlist.data.SearchUpgradeBenchmark.createPreviousLibrary
import app.podlist.data.SearchUpgradeBenchmark.find
import java.nio.file.Path
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import org.junit.jupiter.api.io.TempDir

class SearchUpgradeTest {
    @Test
    fun existingEpisodesAreSearchableOnFirstOpenAndReopen(@TempDir directory: Path) {
        val sizes = if (java.lang.Boolean.getBoolean("podlist.bench.full")) listOf(90_000, 1_000_000) else listOf(100, 1100)
        for (count in sizes) SearchUpgradeBenchmark.run(directory, count, ::println)
    }

    @Test
    fun alreadyIndexedLibraryKeepsItsOriginalFullDetailIndex(@TempDir directory: Path) {
        val file = directory.resolve("existing-index.sqlite")
        createPreviousLibrary(file, 100)
        LocalDatabase(file.toString()).use { db ->
            // Reproduce the earlier migration 2 without changing the ledger.
            db.execute("DROP TABLE episode_search")
            db.execute("""CREATE VIRTUAL TABLE episode_search USING fts5(title_folded, description_folded,
                content='episode', content_rowid='rowid', tokenize='trigram')""")
            db.execute("INSERT INTO episode_search(episode_search) VALUES ('rebuild')")
        }
        LocalDatabase(file.toString()).use { db ->
            assertTrue(db.pendingSearchUpgrade() == null)
            assertEquals(listOf("ep-100"), db.find("quasar"))
            assertEquals(1, db.query("SELECT rowid FROM episode_search WHERE episode_search MATCH 'quasar'").size)
            db.execute("UPDATE episode SET description_folded='changed' WHERE id='ep-100'")
            assertTrue(db.find("quasar").isEmpty())
        }
    }

    @Test
    fun interruptedUpgradeRetainsSearchAndTracksEditsOnEitherSideOfTheCursor(@TempDir directory: Path) {
        val path = directory.resolve("interrupted.sqlite")
        createPreviousLibrary(path, 1200)
        LocalDatabase(path.toString()).use { db ->
            assertFalse(db.searchReady())
            var checks = 0
            checkNotNull(db.pendingSearchUpgrade()).use { upgrade ->
                assertFalse(upgrade.prepareIndexes { ++checks < 3 })
            }
            assertEquals(listOf("ep-1200"), db.find("quasar"))
            checkNotNull(db.pendingSearchUpgrade()).use { upgrade ->
                assertTrue(upgrade.prepareIndexes { true })
                assertTrue(upgrade.indexNextBatch())
            }
            assertEquals("ep-1200", DatabaseCarSource(db).search("quasar").single().id)
            db.execute("UPDATE episode SET title_folded='🌙cobalt' WHERE rowid IN (2, 1050)")
            db.execute("DELETE FROM episode WHERE rowid IN (1, 1051)")
            db.execute("UPDATE episode SET description_folded='changed' WHERE rowid = 1200")
            db.execute("INSERT INTO episode (rowid,id,subscription_id,guid,title,title_folded,description,description_folded,published,audio_url) VALUES (1,'new','s','new','new','🌙cobalt','','',2000,'a')")
            assertEquals(listOf("new", "ep-1050", "ep-2"), db.find("🌙cobalt"))
            // Simulate a failed commit after the FTS insert. Retrying must not
            // leave duplicate terms or advance the cursor past the failed batch.
            db.execute("CREATE TRIGGER fail_batch BEFORE UPDATE ON android_search_progress BEGIN SELECT RAISE(ABORT, 'failed write'); END")
            checkNotNull(db.pendingSearchUpgrade()).use { upgrade ->
                assertFailsWith<androidx.sqlite.SQLiteException> { upgrade.indexNextBatch() }
            }
            db.execute("DROP TRIGGER fail_batch")
            assertEquals(512L, db.query("SELECT last_rowid FROM android_search_progress").single()["last_rowid"])
        }
        LocalDatabase(path.toString()).use { db ->
            assertFalse(db.searchReady())
            db.execute("""UPDATE episode SET title_folded='a%b_c"d', description_folded='xyzaaxxxyz' WHERE rowid=900""")
            val words = listOf("🌙cobalt", "Science cobalt", "a%b_c\"d", "a%b", "b_c", "xyz", "xyzaaxyz", "galaxy", "field notes")
            val expected = words.associateWith { db.find(it) }
            assertEquals(listOf("ep-900"), expected["a%b_c\"d"])
            assertEquals(listOf("new", "ep-1050", "ep-2"), db.find("🌙cobalt"))
            checkNotNull(db.pendingSearchUpgrade()).use { upgrade ->
                assertTrue(upgrade.prepareIndexes { true })
                while (upgrade.indexNextBatch()) { /* resume */ }
            }
            assertTrue(db.searchReady())
            assertEquals(expected, words.associateWith { db.find(it) })
            assertEquals(listOf("new", "ep-1050", "ep-2"), db.find("🌙cobalt"))
            assertTrue(db.find("quasar").isEmpty())
            db.execute("UPDATE episode SET title_folded='moonstone' WHERE rowid = 2")
            assertEquals(listOf("ep-2"), db.find("moonstone"))
            db.execute("INSERT INTO episode_search(episode_search,rank) VALUES ('integrity-check',1)")
        }
    }

}
