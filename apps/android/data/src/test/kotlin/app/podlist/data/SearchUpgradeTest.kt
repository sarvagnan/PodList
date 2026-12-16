package app.podlist.data

import androidx.sqlite.driver.bundled.BundledSQLiteDriver
import java.nio.file.Files
import java.nio.file.Path
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.time.measureTime
import org.junit.jupiter.api.io.TempDir

class SearchUpgradeTest {
    @Test
    fun existingEpisodesAreSearchableOnFirstOpenAndReopen(@TempDir directory: Path) {
        val sizes = if (java.lang.Boolean.getBoolean("podlist.bench.full")) listOf(90_000, 1_000_000) else listOf(100)
        for (count in sizes) {
            val file = directory.resolve("before-search-$count.sqlite")
            createPreviousLibrary(file, count)
            val before = Files.size(file)
            fun openAndCheck() = measureTime {
                LocalDatabase(file.toString()).use { db ->
                    val matches = db.query("SELECT rowid FROM episode_search WHERE episode_search MATCH 'quasar'")
                    assertEquals(count.toLong(), matches.single()["rowid"])
                }
            }
            val upgrade = openAndCheck()
            val after = Files.size(file)
            val reopen = openAndCheck()
            println("Episodes=$count beforeBytes=$before afterBytes=$after upgrade=$upgrade reopen=$reopen")
        }
    }

    // Seed the pre-index schema directly. Creating a current Library and deleting the
    // indexes would leave free pages and distort the measurement of file growth.
    private fun createPreviousLibrary(path: Path, count: Int) {
        BundledSQLiteDriver().open(path.toString()).use { connection ->
            fun execute(sql: String) = connection.prepare(sql).use { it.step() }
            execute("BEGIN")
            execute("CREATE TABLE android_migration (scope TEXT NOT NULL, id INTEGER NOT NULL, name TEXT NOT NULL, PRIMARY KEY (scope, id))")
            for ((scope, migrations) in listOf("shared" to SharedSchema.migrations, "client" to SharedSchema.clientMigrations,
                "device" to SharedSchema.deviceMigrations, "android" to SharedSchema.androidMigrations)) {
                for (migration in migrations) {
                    migration.statements.forEach { execute(it) }
                    execute("INSERT INTO android_migration VALUES ('$scope', ${migration.id}, '${migration.name}')")
                }
            }
            execute("INSERT INTO subscription (id, feed_url, title, title_folded, subscribed_at) VALUES ('s', 'f', 'Science', 'science', 0)")
            execute("""
                WITH RECURSIVE numbers(n) AS (VALUES(1) UNION ALL SELECT n + 1 FROM numbers WHERE n < $count),
                episodes AS (
                    SELECT n, 'field notes ' || n AS title,
                        'recording ' || n || ' from station ' || (n % 937) ||
                        ' in the southern hemisphere. today we examine the latest images from the telescope and discuss how astronomers measure the distance to a distant ' ||
                        CASE WHEN n = $count THEN 'quasar' ELSE 'galaxy' END AS description
                    FROM numbers
                )
                INSERT INTO episode(id, subscription_id, guid, title, title_folded, description, description_folded, published, duration, audio_url)
                SELECT 'ep-' || n, 's', n, title, title, description, description, n, 1800, 'https://example.test/' || n FROM episodes
            """)
            execute("COMMIT")
        }
    }
}
