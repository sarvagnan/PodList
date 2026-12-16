package app.podlist.data

import androidx.sqlite.driver.bundled.BundledSQLiteDriver
import app.podlist.domain.View
import app.podlist.domain.ViewFilter
import app.podlist.domain.ViewSort
import java.io.File
import java.nio.file.Files
import java.nio.file.Path
import kotlin.time.measureTime

// Shared by the host and instrumentation tests. Never included in the app.
object SearchUpgradeBenchmark {
    fun LocalDatabase.find(text: String) =
        evaluate(View("v", "Search", ViewFilter(text = text), ViewSort.PublishedDesc, 50), 0).map { it["id"] }

    fun run(directory: Path, count: Int, report: (String) -> Unit) {
        val file = directory.resolve("before-search-$count.sqlite")
        createPreviousLibrary(file, count)
        val before = Files.size(file)
        fun storage() = listOf("", "-wal", "-shm").sumOf { File(file.toString() + it).length() }
        var peak = before
        lateinit var database: LocalDatabase
        val open = measureTime { database = LocalDatabase(file.toString()) }
        database.use { db ->
            peak = maxOf(peak, storage())
            val lookup = measureTime { check(db.find("quasar") == listOf("ep-$count")) }
            val batches = mutableListOf<Long>()
            db.pendingSearchUpgrade().use { upgrade ->
                val indexes = measureTime { if (upgrade != null) check(upgrade.prepareIndexes { true }) }
                peak = maxOf(peak, storage())
                val build = measureTime {
                    if (upgrade != null) do {
                        val more: Boolean
                        val batch = measureTime { more = upgrade.indexNextBatch() }
                        batches.add(batch.inWholeMilliseconds)
                        peak = maxOf(peak, storage())
                    } while (more)
                }
                val p95 = batches.sorted().getOrNull(batches.size * 95 / 100)
                report("Episodes=$count open=$open lookup=$lookup indexes=$indexes build=$build batchP95ms=$p95 maxMs=${batches.maxOrNull()}")
            }
            check(db.query("SELECT rowid FROM episode_search WHERE episode_search MATCH 'qua'").size == 1)
            check(db.find("quasar") == listOf("ep-$count"))
        }
        val after = Files.size(file)
        val reopen = measureTime {
            LocalDatabase(file.toString()).use { db ->
                check(db.pendingSearchUpgrade() == null)
                check(db.find("quasar") == listOf("ep-$count"))
            }
        }
        report("Episodes=$count beforeBytes=$before afterBytes=$after sampledPeakBytes=$peak reopen=$reopen")
    }

    // Seed the pre-index schema directly. Creating a current Library and deleting the
    // indexes would leave free pages and distort the measurement of file growth.
    fun createPreviousLibrary(path: Path, count: Int) {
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
