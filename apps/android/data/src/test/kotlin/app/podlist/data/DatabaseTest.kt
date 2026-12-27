package app.podlist.data

import app.podlist.domain.*
import java.nio.file.Files
import java.nio.file.Path
import kotlinx.serialization.json.*
import org.junit.jupiter.api.DynamicTest
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.TestFactory
import kotlin.test.*

private val protocol = Path.of(System.getProperty("podlist.protocol"))
private fun document(path: Path) = ProtocolJson.parseToJsonElement(Files.readString(path))
private inline fun <reified T> JsonElement.decode(): T = ProtocolJson.decodeFromJsonElement(this)

class DatabaseTest {
    @TestFactory
    fun `Views on real bundled SQLite`() = document(protocol.resolve("views.json")).jsonObject.let { fixture ->
        fixture.getValue("cases").jsonArray.map { caseElement ->
            val case = caseElement.jsonObject
            DynamicTest.dynamicTest("view: ${case.getValue("name").jsonPrimitive.content}") {
                LocalDatabase(":memory:").use { db ->
                    val subscriptions = fixture.getValue("subscriptions").decode<List<Subscription>>()
                    val episodes = (case["episodes"] ?: fixture.getValue("episodes")).decode<List<Episode>>()
                    db.upsertLibrary(subscriptions, episodes)
                    db.saveState(fixture.getValue("state").decode())
                    val query = case.getValue("view").jsonObject
                    val compiled = ViewQuery.compile(query.getValue("filter").decode(), query.getValue("sort").decode(),
                        query.getValue("limit").jsonPrimitive.longOrNull, (case["now"] ?: fixture.getValue("now")).jsonPrimitive.long)
                    val actual = db.query(compiled.sql, compiled.params).map { it.getValue("id") as String }
                    assertEquals(case.getValue("expected").decode<List<String>>(), actual)
                }
            }
        }
    }

    @Test
    fun `In Progress counts each unplayed episode once across playlists and keeps unsubscribed entries`() {
        LocalDatabase(":memory:").use { db ->
            db.execute("""INSERT INTO subscription (id, feed_url, title, subscribed_at, unsubscribed_at)
                VALUES ('s', 'feed', 'Show', 1, NULL), ('old', 'old-feed', 'Old show', 1, 2)""")
            db.execute("""INSERT INTO episode (id, subscription_id, guid, title, description, published, audio_url)
                VALUES ('b', 's', 'b', 'B', '', 20, ''),
                       ('a', 'old', 'a', 'A', '', 20, ''),
                       ('c', 's', 'c', 'C', '', 10, ''),
                       ('played', 's', 'd', 'Played', '', 30, ''),
                       ('zero', 's', 'e', 'Zero', '', 40, '')""")
            db.execute("""INSERT INTO entry_index (playlist_id, episode_id, ordinal, position)
                VALUES ('p', 'a', 0, 0), ('q', 'a', 0, 0.5),
                       ('p', 'b', 1, 2), ('q', 'b', 1, 3),
                       ('p', 'c', 2, 4), ('p', 'played', 3, 5), ('q', 'zero', 2, 0)""")
            db.execute("INSERT INTO episode_state (episode_id, played_at, starred) VALUES ('played', 1, 1), ('c', NULL, 1)")

            val filter = ViewFilter(played = PlayedFilter.InProgress)
            val view = View("v", "In Progress", filter, ViewSort.PublishedDesc, null)
            assertEquals(listOf("a", "b", "c"), db.evaluate(view, 0).map { it["id"] })
            val page = db.evaluatePaged(view, 0, pageLimit = 2)
            assertEquals(listOf("a", "b"), page.rows.map { it["id"] })
            assertEquals(3, page.totalCount)
            assertEquals(2, db.evaluatePaged(view.copy(limit = 2), 0, pageLimit = 1).totalCount)
            assertEquals(listOf("c"), db.evaluate(view.copy(filter = filter.copy(starred = true)), 0).map { it["id"] })
            assertTrue(db.evaluate(view.copy(filter = filter.copy(notInAnyPlaylist = true)), 0).isEmpty())

            for (query in listOf(ViewQuery.compile(view.copy(limit = 200), 0), ViewQuery.compileCount(filter, 0))) {
                val plan = db.query("EXPLAIN QUERY PLAN ${query.sql}", query.params).joinToString("\n") { it["detail"].toString() }
                assertTrue(plan.contains("SEARCH e ") && !plan.contains("CORRELATED"),
                    "Expected episode lookups by in-progress ID, got:\n$plan")
            }
        }
    }

    @Test
    fun `In Progress pages match the full list in every order as playlist density changes`() {
        LocalDatabase(":memory:").use { db ->
            db.execute("INSERT INTO subscription (id, feed_url, title, subscribed_at, unsubscribed_at) VALUES ('s', 'f', 'Show', 1, 2)")
            db.execute("""WITH RECURSIVE seq(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM seq WHERE n < 1200)
                INSERT INTO episode (id, subscription_id, guid, title, description, published, duration, audio_url)
                SELECT 'e'||n, 's', 'g'||n, 'Title', '', n/2, CASE WHEN n%7 <> 0 THEN n%13 END, '' FROM seq""")
            db.execute("INSERT INTO entry_index SELECT 'p', id, rowid, 1 FROM episode")
            db.execute("INSERT INTO entry_index SELECT 'q', id, rowid, 2 FROM episode WHERE rowid%3 = 0")
            db.execute("INSERT INTO episode_state (episode_id, played_at) SELECT id, 1 FROM episode WHERE rowid%5 = 0")
            val filter = ViewFilter(played = PlayedFilter.InProgress)
            fun checkPages(count: Int, expectDense: Boolean) {
                for (sort in ViewSort.entries) {
                    val view = View("v", "", filter, sort, null)
                    val all = db.evaluate(view, 0)
                    assertEquals(count, all.size)
                    val page = db.evaluatePaged(view, 0, pageLimit = 50)
                    assertEquals(all.take(50), page.rows)
                    assertEquals(count, page.totalCount)
                    var dense: Boolean? = null
                    val query = ViewQuery.compile(filter, sort, 50, 0) { probe ->
                        db.query(probe).isNotEmpty().also { dense = it }
                    }
                    assertEquals(expectDense, dense)
                    for (offset in listOf(count - 3, count)) {
                        assertEquals(all.drop(offset), db.query("${query.sql} OFFSET ?", query.params + offset))
                    }
                    val car = CarLibrary.viewPage(view, 0, offset = 2, limit = 5) { db.query(it).isNotEmpty() }
                    assertEquals(all.drop(2).take(5), db.query(car.sql, car.params))
                }
            }
            checkPages(960, expectDense = true)
            db.execute("UPDATE entry_index SET position = 0 WHERE ordinal > 10")
            checkPages(8, expectDense = false)
            db.execute("UPDATE entry_index SET position = 1")
            db.execute("DROP INDEX entry_index_in_progress")
            checkPages(960, expectDense = false)
        }
    }

    @TestFactory
    fun `every sync State survives SQLite document and index mapping`() = Files.walk(protocol.resolve("vectors")).use { paths ->
        paths.filter { Files.isRegularFile(it) && it.toString().endsWith(".json") }.sorted().toList()
    }.map { path -> DynamicTest.dynamicTest("SQLite State: ${path.fileName}") {
        val vector = document(path).jsonObject
        val states = listOf(vector.getValue("initial"), vector.getValue("expected")) + vector["checkpoints"]?.jsonArray.orEmpty()
        LocalDatabase(":memory:").use { db ->
            for (element in states) {
                val state = element.decode<State>()
                db.saveState(state)
                assertEquals(state, db.loadState())
                assertEquals(StateIndex.stateToRows(state)["entry_index"]?.size?.toLong(), db.query("SELECT count(*) AS n FROM entry_index").single()["n"])
                val expected = state.playlists.flatMap { p -> p.entries.mapIndexed { i, e -> listOf(p.id, e.episodeId, i.toLong(), e.position) } }.toSet()
                val actual = db.query("SELECT * FROM entry_index").map { listOf(it["playlist_id"], it["episode_id"], it["ordinal"], (it["position"] as Number).toDouble()) }.toSet()
                assertEquals(expected, actual)
                assertEquals(state, StateIndex.rowsToState(StateIndex.stateToRows(state)))
            }
        }
    } }

    @Test
    fun `Mentions backfills a populated older schema and survives reopening`() {
        val fixture = document(protocol.resolve("migrations.json")).jsonObject.getValue("mentions").jsonObject
        val path = Files.createTempFile("podlist-mentions-", ".sqlite")
        try {
            RustSqliteDriver.open(path.toString()).use { connection ->
                fun execute(sql: String) = connection.prepare(sql).use { it.step() }
                execute("CREATE TABLE android_migration (scope TEXT NOT NULL, id INTEGER NOT NULL, name TEXT NOT NULL, PRIMARY KEY (scope, id))")
                for ((scope, migrations) in listOf("shared" to SharedSchema.migrations.filter { it.id <= fixture.getValue("schemaVersion").jsonPrimitive.int }, "client" to SharedSchema.clientMigrations)) {
                    for (migration in migrations) {
                        for (statement in migration.statements) execute(statement)
                        execute("INSERT INTO android_migration (scope, id, name) VALUES ('$scope', ${migration.id}, '${migration.name}')")
                    }
                }
                execute("INSERT INTO subscription (id, feed_url, title, subscribed_at) VALUES ('s', 'f', 'ПОДКАСТ', 0)")
                for (table in listOf("subscription", "episode")) {
                    val row = fixture.getValue(table).jsonObject
                    val columns = row.keys.joinToString(",")
                    val placeholders = row.keys.joinToString(",") { "?" }
                    connection.prepare("INSERT INTO $table ($columns) VALUES ($placeholders)").use { stmt ->
                        row.values.forEachIndexed { index, v ->
                            val value = v.jsonPrimitive
                            if (value.isString) stmt.bindText(index + 1, value.content) else stmt.bindLong(index + 1, value.long)
                        }
                        stmt.step()
                    }
                }
                for (i in 0 until 260) execute("INSERT INTO episode (id, subscription_id, guid, title, description, published, audio_url) VALUES ('$i', 's', '$i', 'Café', 'Straße é', 1, 'audio')")
                execute("INSERT INTO sync_meta (key, value) VALUES ('ruleSince:s', '123')")
                execute("INSERT INTO download_rule (subscription_id, device_id, mode, keep_at_most) VALUES ('s', 'phone', 'allNew', NULL)")
            }
            repeat(2) {
                LocalDatabase(path.toString()).use { db ->
                    for (table in listOf("subscription", "episode")) {
                        val expected = fixture.getValue("expected").jsonObject.getValue(table).jsonObject
                        val row = db.query("SELECT * FROM $table WHERE id = ?", listOf(expected.getValue("id").jsonPrimitive.content)).single()
                        for ((key, value) in expected) assertEquals(value.jsonPrimitive.content, row[key])
                    }
                    val compiled = ViewQuery.compile(ViewFilter(text = "CAFE STRASSE ПОДКАСТ É"), ViewSort.PublishedDesc, null, 1L)
                    assertEquals(260, db.query(compiled.sql, compiled.params).size)
                    assertEquals("Café", db.query("SELECT title FROM episode WHERE id = '0'").single()["title"])
                    assertEquals("123", db.getMeta("ruleSince:s"))
                    assertNull(db.query("SELECT since FROM download_rule").single()["since"])
                }
            }
        } finally { Files.deleteIfExists(path) }
    }

    @Test
    fun `migrations exactly match shared and web SQL sources`() {
        val repo = Path.of(System.getProperty("podlist.repo"))
        val source = Files.readString(repo.resolve("packages/domain/src/Sql.ts"))
            .substringAfter("export const migrations:").substringBefore("/** Runs the shared")
        val bodies = Regex("statements: \\[([\\s\\S]*?)\\n    ]").findAll(source).map { it.groupValues[1] }.toList()
        fun normalize(sql: String) = sql.trim().replace(Regex("\\s+"), " ").replace("( ", "(").replace(" )", ")")
        val statements = bodies.flatMap { body ->
            val withoutComments = body.replace(Regex("//[^\\n]*"), "")
            Regex("`([^`]+)`|\"([^\"\\n]+)\"").findAll(withoutComments).map { match ->
                match.groupValues[1].ifEmpty { match.groupValues[2] }
            }.toList()
        }
        assertEquals(statements.map(::normalize), SharedSchema.migrations.flatMap { it.statements }.map(::normalize))
        val identities = Regex("id: (\\d+),\\s+name: \"([^\"]+)\"").findAll(source).map { it.groupValues[1].toInt() to it.groupValues[2] }.toList()
        assertEquals(identities, SharedSchema.migrations.map { it.id to it.name })
        val web = Files.readString(repo.resolve("packages/web/src/platform/LocalDb.ts"))
        val clientRecord = Regex("""(?m)^const sharedClientMigrations = \{\r?\n([\s\S]*?)^\}""")
            .findAll(web).single().groupValues[1]
        val clientSql = Regex("sql`([^`]+)`").findAll(clientRecord).map { normalize(it.groupValues[1]) }.toList()
        assertEquals(clientSql, SharedSchema.clientMigrations.flatMap { it.statements }.map(::normalize))
        val clientIdentities = Regex("\"(\\d+)_([^\"]+)\": Effect\\.gen\\(").findAll(clientRecord)
            .map { it.groupValues[1].toInt() to it.groupValues[2] }.toList()
        assertEquals(clientIdentities, SharedSchema.clientMigrations.map { it.id to it.name })
    }

    @Test
    fun `edits outbox sequence confirmed State and cursors persist independently`() {
        val path = Files.createTempFile("podlist-native-", ".sqlite")
        try {
            val deviceId: String
            val first: Operation
            LocalDatabase(path.toString()).use { db ->
                val initial = db.ensureState()
                db.saveConfirmed(initial, 7)
                db.upsertLibrary(emptyList(), emptyList(), 17)
                first = db.record(Change.AddEntry(DefaultPlaylistId, "a", Placement.Last), 100, "stable-id")
                assertEquals(0L, first.sequence)
                deviceId = first.deviceId
                assertEquals(listOf(first), db.outbox())
                assertEquals(initial, db.confirmedState())
                val state = db.loadState()
                assertFails { db.record(Change.SetStar("b", true), 200, "stable-id") }
                assertEquals(state, db.loadState())
                assertEquals("1", db.getMeta("sequence"))
                assertEquals(listOf(first), db.outbox())
                assertFailsWith<IllegalStateException> {
                    db.transaction {
                        setMeta("userCursor", "999")
                        execute("DELETE FROM entry_index")
                        error("rollback")
                    }
                }
                assertEquals("7", db.getMeta("userCursor"))
                assertEquals(1L, db.query("SELECT count(*) AS n FROM entry_index").single()["n"])
            }
            LocalDatabase(path.toString()).use { db ->
                assertEquals(deviceId, db.getMeta("deviceId"))
                assertEquals(listOf(first), db.outbox())
                assertEquals("7", db.getMeta("userCursor"))
                assertEquals("17", db.getMeta("catalogueCursor"))
                val second = db.record(Change.SetStar("a", true), 200, "second-id")
                assertEquals(1L, second.sequence)
                assertEquals(deviceId, second.deviceId)
                assertEquals(listOf(first, second), db.outbox())
                assertTrue(db.loadState().episodeStates.getValue("a").starred)
                assertTrue(db.confirmedState()!!.episodeStates.isEmpty())
                assertEquals(10L, db.query("SELECT count(*) AS n FROM android_migration").single()["n"])
                assertEquals("0", db.getMeta("pushedOutboxSeq"))
                assertTrue(db.query("PRAGMA table_info(episode)").any { it["name"] == "chapters_url" })
                assertTrue(db.query("PRAGMA table_info(episode)").any { it["name"] == "chapters_fetched_at" })
            }
        } finally { Files.deleteIfExists(path) }
    }

    @Test
    fun `Library pages roll back on invalid Episode and preserve State`() {
        LocalDatabase(":memory:").use { db ->
            val state = db.ensureState()
            db.upsertLibrary(emptyList(), emptyList(), 10)
            val invalid = Episode("missing", "absent", "g", "t", "", 0, null, "https://example.test/audio", null, emptyList(), null)
            assertFails { db.upsertLibrary(emptyList(), listOf(invalid), 11) }
            assertEquals("10", db.getMeta("catalogueCursor"))
            assertTrue(db.query("SELECT * FROM episode").isEmpty())
            assertEquals(state, db.loadState())
        }
    }

    @Test
    fun `WAL uses synchronous FULL for power-loss durability`() {
        val path = Files.createTempFile("podlist-sync-full-", ".sqlite")
        try {
            LocalDatabase(path.toString()).use { db ->
                assertEquals(2L, db.query("PRAGMA synchronous").single()["synchronous"])
            }
        } finally {
            Files.deleteIfExists(path)
            Files.deleteIfExists(Path.of("$path-wal"))
            Files.deleteIfExists(Path.of("$path-shm"))
        }
    }

    @Test
    fun `external writes invalidate all cached entries before data_version advances`() {
        val path = Files.createTempFile("podlist-dv-interleave-", ".sqlite")
        try {
            LocalDatabase(path.toString()).use { db1 ->
                val base = db1.ensureState()
                db1.saveConfirmed(base, 1L)
                // Populate both cachedState and cachedConfirmedState on db1
                assertEquals(base, db1.loadState())
                assertEquals(base, db1.confirmedState())

                LocalDatabase(path.toString()).use { db2 ->
                    val externalState = base.copy(
                        episodeStates = mapOf("ep-ext" to EpisodeState("ep-ext", null, starred = true))
                    )
                    db2.saveState(externalState)

                    // Writing confirmedState on db1 must invalidate db1's stale cachedState before advancing data_version
                    val confirmedV2 = base.copy(trashDays = 14L)
                    db1.saveConfirmed(confirmedV2, 2L)
                    assertEquals(externalState, db1.loadState())
                    assertEquals(confirmedV2, db1.confirmedState())

                    // External write to confirmedState must also invalidate db1's cachedConfirmedState when db1 reads loadState
                    val confirmedV3 = base.copy(trashDays = 30L)
                    db2.saveConfirmed(confirmedV3, 3L)
                    assertEquals(externalState, db1.loadState())
                    assertEquals(confirmedV3, db1.confirmedState())

                    // External write followed by saveState on db1 must not diff against stale cachedState
                    val externalState2 = externalState.copy(
                        playlists = listOf(
                            externalState.playlists.single().copy(entries = listOf(Entry("ep-from-db2", 5.0, 50L)))
                        )
                    )
                    db2.saveState(externalState2)
                    val db1Next = externalState2.copy(trashDays = 7L)
                    db1.saveState(db1Next)
                    assertEquals(db1Next, db2.loadState())
                    assertEquals(1L, db2.query("SELECT count(*) AS n FROM entry_index WHERE episode_id = 'ep-from-db2'").single()["n"])
                }
            }
        } finally {
            Files.deleteIfExists(path)
            Files.deleteIfExists(Path.of("$path-wal"))
            Files.deleteIfExists(Path.of("$path-shm"))
        }
    }

    @Test
    fun `FTS5 query plan and edge cases match LIKE semantics`() {
        LocalDatabase(":memory:").use { db ->
            db.ensureState()
            val sub = Subscription("s1", "https://example.test/rss", "Café Science Show", null, null, null, 1L, null, null, PlaybackSettingsOverride())
            val eps = listOf(
                Episode("e1", "s1", "g1", "Quantum Mechanics 101", "Notes with 100% \"quotes\" and _underscores_ and \\slash\\", 100L, 1200.0, "https://example.test/1.mp3", null, emptyList(), null),
                Episode("e2", "s1", "g2", "AI Agents", "Short ab token", 200L, 900.0, "https://example.test/2.mp3", null, emptyList(), null)
            )
            db.upsertLibrary(listOf(sub), eps)

            // >= 3-char query must use FTS5 episode_search/subscription_search in EXPLAIN QUERY PLAN
            val compiled = ViewQuery.compile(ViewFilter(text = "quantum"), ViewSort.PublishedDesc, 50, 1000L)
            val plan = db.query("EXPLAIN QUERY PLAN ${compiled.sql}", compiled.params).joinToString("\n") { it["detail"].toString() }
            assertTrue(plan.contains("episode_search") && plan.contains("subscription_search"), "Expected FTS5 plan, got:\n$plan")
            assertEquals(listOf("e1"), db.query(compiled.sql, compiled.params).map { it["id"] })

            // Podcast title search matches via subscription_search FTS5
            assertEquals(listOf("e2", "e1"), db.evaluate(View("v", "", ViewFilter(text = "cafe science"), ViewSort.PublishedDesc, null), 1000L).map { it["id"] })

            // Special characters and quotes survive FTS5 escaping + exact LIKE post-filter
            assertEquals(listOf("e1"), db.evaluate(View("v", "", ViewFilter(text = "\"quotes\""), ViewSort.PublishedDesc, null), 1000L).map { it["id"] })
            assertEquals(listOf("e1"), db.evaluate(View("v", "", ViewFilter(text = "100%"), ViewSort.PublishedDesc, null), 1000L).map { it["id"] })
            assertEquals(listOf("e1"), db.evaluate(View("v", "", ViewFilter(text = "_underscores_"), ViewSort.PublishedDesc, null), 1000L).map { it["id"] })
            assertEquals(listOf("e1"), db.evaluate(View("v", "", ViewFilter(text = "\\slash\\"), ViewSort.PublishedDesc, null), 1000L).map { it["id"] })

            // < 3-char fallback still matches accurately
            assertEquals(listOf("e2"), db.evaluate(View("v", "", ViewFilter(text = "ai"), ViewSort.PublishedDesc, null), 1000L).map { it["id"] })
        }
    }

    @Test
    fun `idle commitPull skips writes and notifications while scoped writes preserve exact state`() {
        LocalDatabase(":memory:").use { db ->
            db.ensureState()
            db.saveConfirmed(db.loadState(), 10L)
            var notifications = 0
            db.onChanged = { notifications++ }

            // Idle pull at same cursor does zero notifications
            db.commitPull(PullPage(10L, null, emptyList()), emptyList())
            assertEquals(0, notifications)

            // Scoped entry add / position / move / remove / external execute invalidation
            db.recordAll(
                listOf(
                    Change.AddEntry(DefaultPlaylistId, "e1", Placement.Last),
                    Change.AddEntry(DefaultPlaylistId, "e2", Placement.Last),
                    Change.ReportPosition(DefaultPlaylistId, "e1", 42.5, 1000L),
                    Change.MoveEntry(DefaultPlaylistId, "e2", null),
                    Change.SetStar("e1", true)
                ),
                recordedAt = 1000L,
                triggerSync = false
            )
            assertEquals(1, notifications)
            val state = db.loadState()
            assertEquals(listOf("e2", "e1"), state.playlists.single().entries.map { it.episodeId })
            assertEquals(42.5, db.query("SELECT position FROM entry_index WHERE episode_id = 'e1'").single()["position"])
            assertEquals(0L, db.query("SELECT ordinal FROM entry_index WHERE episode_id = 'e2'").single()["ordinal"])
            assertEquals(1L, db.query("SELECT ordinal FROM entry_index WHERE episode_id = 'e1'").single()["ordinal"])

            // External direct SQL mutation invalidates cached state
            db.execute("DELETE FROM episode_state")
            assertTrue(db.loadState().episodeStates.isEmpty())
        }
    }

    @Test
    fun `saveState snapshots caller-owned mutable collections so in-place mutations persist across reopen`() {
        val path = Files.createTempFile("podlist-mutable-save-", ".sqlite")
        try {
            val entries = mutableListOf(Entry("e1", 10.0, 100L))
            val playlists = mutableListOf(
                Playlist(DefaultPlaylistId, "Default", true, true, entries, "e1", mutableListOf(), mutableListOf(), mutableListOf())
            )
            val episodeStates = mutableMapOf("e1" to EpisodeState("e1", null, starred = false))
            val subIds = mutableListOf("sub-1")
            val views = mutableListOf(
                View("v1", "Filtered", ViewFilter(podcasts = PodcastFilter(PodcastMode.Include, subIds)), ViewSort.PublishedDesc, null)
            )
            val rules = mutableListOf(DownloadRule("sub-1", "dev-1", DownloadMode.OnEntry, null))
            val dayLog = mutableMapOf("sub-1" to 30.0)
            val listeningLog = mutableMapOf("2026-12-10" to dayLog)
            val state = State(
                playlists = playlists,
                activePlaylistId = DefaultPlaylistId,
                episodeStates = episodeStates,
                views = views,
                downloadRules = rules,
                playbackSettings = PlaybackSettings(1.0, 0.0, 0.0, false),
                listeningLog = listeningLog,
            )

            LocalDatabase(path.toString()).use { db ->
                db.saveState(state)
                // Mutate caller-owned collections in place and re-save the same State reference
                entries.add(Entry("e2", 42.5, 200L))
                episodeStates["e1"] = EpisodeState("e1", Played(300L, PlayedSource.User), starred = true)
                subIds.add("sub-2")
                rules.add(DownloadRule("sub-2", "dev-1", DownloadMode.AllNew, 5L, 1000L))
                dayLog["sub-1"] = 90.0
                listeningLog["2026-12-11"] = mutableMapOf("sub-2" to 15.0)
                db.saveState(state)
                assertEquals(listOf("e1", "e2"), db.loadState().playlists.single().entries.map { it.episodeId })
            }

            LocalDatabase(path.toString()).use { reopened ->
                val loaded = reopened.loadState()
                assertEquals(listOf("e1", "e2"), loaded.playlists.single().entries.map { it.episodeId })
                assertEquals(42.5, reopened.query("SELECT position FROM entry_index WHERE episode_id = 'e2'").single()["position"])
                assertTrue(loaded.episodeStates.getValue("e1").starred)
                assertEquals(listOf("sub-1", "sub-2"), loaded.views.single().filter.podcasts!!.subscriptionIds)
                assertEquals(2, loaded.downloadRules.size)
                assertEquals(90.0, loaded.listeningLog!!["2026-12-10"]!!["sub-1"])
                assertEquals(15.0, loaded.listeningLog!!["2026-12-11"]!!["sub-2"])
            }
        } finally {
            Files.deleteIfExists(path)
            Files.deleteIfExists(Path.of("$path-wal"))
            Files.deleteIfExists(Path.of("$path-shm"))
        }
    }
}
