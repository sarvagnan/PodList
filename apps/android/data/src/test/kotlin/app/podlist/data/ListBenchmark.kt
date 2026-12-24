package app.podlist.data

import app.podlist.domain.*
import java.io.File
import java.nio.file.Files
import java.nio.file.Path
import java.security.MessageDigest
import kotlin.io.path.exists
import kotlin.time.Duration
import kotlin.time.DurationUnit.MILLISECONDS
import kotlin.time.measureTime
import kotlin.time.measureTimedValue

/**
 * Times lists and searches on two copies of one synthetic Library, one that Kotlin reads and one that
 * is lent to Rust. Every call goes to one and then the other, so both have the same load, and both
 * have to give the same answer. Never included in the app.
 */
object ListBenchmark {
    private const val Now = 1_790_000_000_000L
    private const val Page = 200
    private val subjects = listOf("The night sky", "Market prices", "River traffic", "Woodworking", "Railways", "Coastal weather")
    private const val Notes = "This episode starts in the field and follows the question back to the people who work on it. The host asks how the methods changed over time, and which measurements the team still relies on. The conversation covers the tools, the records, and the details that are easy to miss on a first visit. "

    /** Equal dates and lengths, unknown lengths, a Podcast that was left, Played, Starred and Entries. */
    fun fill(file: Path, count: Int) = LocalDatabase(file.toString()).use { db ->
        db.ensureState()
        for ((key, value) in listOf("deviceId" to "bench", "registeredAt" to "1", "registered" to "true", "serverProtocolVersion" to "12")) db.setMeta(key, value)
        val podcasts = (0..(count - 1) / 500).map { Subscription("pod-$it", "https://example.test/$it", "Synthetic Podcast ${it + 1}", null, null, null, 1,
            if (it % 20 == 19) 5 else null, null, PlaybackSettingsOverride()) }
        db.upsertLibrary(podcasts, emptyList(), 0, true)
        fun id(n: Int) = "%08x-ep-%d".format((n * 2654435761L).toInt(), n)
        for (start in 0 until count step 2_000) db.upsertLibrary(emptyList(), (start until minOf(count, start + 2_000)).map { n ->
            val subject = subjects[n % 6]
            Episode(id(n), "pod-${n / 500}", "guid-$n", "$subject — Episode ${n + 1}", "Field notes on ${subject.lowercase()}, episode ${n + 1}. ${if (n % 997 == 0) "Zanzibar quokka. " else ""}${Notes.repeat(3)}",
                Now - (n.toLong() * 7919 % 100_003) * 3_000_000, if (n % 50 == 7) null else 180.0 + n.toLong() * 193 % 4800, "https://example.test/$n.mp3", null, emptyList(), null)
        }, (start + 2_000).toLong(), start + 2_000 < count)
        val state = State.initial()
        db.saveState(state.copy(
            episodeStates = (0 until count step 30).associate { id(it) to EpisodeState(id(it), Played(100, PlayedSource.User), it % 600 == 0) } +
                (3 until count step 2_000).associate { id(it) to EpisodeState(id(it), null, true) }))
        for (n in 0 until 150) db.record(Change.AddEntry(state.activePlaylistId, id(n * 7 + 1), Placement.Last), 200L + n)
        db.setMeta("userCursor", "1")
    }

    private class Times { val kotlin = ArrayList<Duration>(); val rust = ArrayList<Duration>() }
    private fun List<Duration>.cell() = sorted().map { it.toDouble(MILLISECONDS) }.let { "%8.2f (%.2f-%.2f)".format(it[it.size / 2], it.first(), it.last()) }
    private fun digest(text: String) = MessageDigest.getInstance("SHA-256").digest(text.toByteArray()).take(6).joinToString("") { "%02x".format(it) }

    fun run(directory: Path, count: Int, rounds: Int, only: String?, report: (String) -> Unit) {
        val source = directory.resolve("list-bench-$count.sqlite")
        if (!source.exists()) {
            val making = directory.resolve("list-bench-$count.making")
            report("filled in ${measureTime { fill(making, count) }}")
            Files.move(making, source)
        }
        val work = Files.createTempDirectory(directory, "run")
        try { compare(source, work, rounds, only, report) } finally { work.toFile().deleteRecursively() }
    }

    private fun compare(source: Path, work: Path, rounds: Int, only: String?, report: (String) -> Unit) {
        fun open(lent: Boolean): LocalDatabase {
            val file = work.resolve(if (lent) "lent.sqlite" else "kotlin.sqlite")
            if (!file.exists()) Files.copy(source, file)
            return LocalDatabase(file.toString()).also { PortableLibrary.attach(it, null as String?, keep = lent); check((it.portable != null) == lent) }
        }
        fun time(name: String, before: (LocalDatabase) -> Unit = {}, read: (LocalDatabase, Int) -> String) {
            if (only != null && only !in name) return
            val times = Times(); val given = StringBuilder()
            val databases = listOf(open(false), open(true))
            try {
                databases.last().portable!!.index { true }
                for (round in 0..rounds) {
                    val answers = arrayOfNulls<String>(2)
                    for (lent in if (round % 2 == 0) listOf(0, 1) else listOf(1, 0)) {
                        before(databases[lent])
                        val (answer, took) = measureTimedValue { read(databases[lent], round) }
                        answers[lent] = answer
                        if (round > 0) (if (lent == 1) times.rust else times.kotlin) += took
                    }
                    check(answers[0] == answers[1]) { "$name differs in round $round" }
                    given.append(answers[1])
                }
            } finally { databases.forEach { it.portable?.close(); it.close() } }
            report("${name.padEnd(34)} kotlin ${times.kotlin.cell()}  rust ${times.rust.cell()}  ${digest(given.toString())}")
        }
        fun LocalDatabase.PagedRows.text() = "$totalCount" + rows.joinToString("") { "${it["id"]}${it["title"]}${it["played_at"]}${it["starred"]}" }
        fun list(name: String, filter: ViewFilter, sort: ViewSort = ViewSort.PublishedDesc, limit: Long? = null) =
            time(name, read = { db, _ -> db.listPaged(View("v", "v", filter, sort, limit), Now, Page).text() })
        val words = listOf("railways", "zanzibar", "market prices", "größe", "episode 777", "night sky", "traffic", "wood", "podcast 27", "river market")
        fun LocalDatabase.search(text: String) = searchPaged(text, Now, Page).text()

        list("all unplayed", ViewFilter(played = PlayedFilter.Unplayed))
        list("everything", ViewFilter())
        list("oldest first", ViewFilter(), ViewSort.PublishedAsc)
        list("shortest first, at most 30 min", ViewFilter(maxDuration = 1800.0), ViewSort.DurationAsc)
        list("longest first", ViewFilter(), ViewSort.DurationDesc)
        list("newest 100", ViewFilter(played = PlayedFilter.Unplayed), limit = 100)
        list("starred", ViewFilter(starred = true))
        list("played", ViewFilter(played = PlayedFilter.Played))
        list("in progress", ViewFilter(played = PlayedFilter.InProgress))
        list("last 7 days", ViewFilter(published = PublishedFilter.LastDays(7)))
        list("in no Playlist", ViewFilter(notInAnyPlaylist = true))
        list("without two Podcasts", ViewFilter(podcasts = PodcastFilter(PodcastMode.Exclude, listOf("pod-1", "pod-2"))))
        list("two Podcasts", ViewFilter(podcasts = PodcastFilter(PodcastMode.Include, listOf("pod-1", "pod-2"))))
        time("a new search", read = { db, round -> db.search(words[round % words.size]) })
        time("search as typed, 8 letters", read = { db, _ -> "river traf".let { all -> (3..10).joinToString("") { db.search(all.take(it)) } } })
        time("search, rare", read = { db, _ -> db.search("zanzibar") })
        time("search, nothing", read = { db, _ -> db.search("qqqxxjj") })
        time("search in a View", read = { db, _ -> db.listPaged(View("v", "v", ViewFilter(text = "night sky", played = PlayedFilter.Unplayed), ViewSort.PublishedDesc, null), Now, Page).text() })
        time("search in the car", read = { db, _ -> DatabaseCarSource(db).search("night sky").joinToString("") { it.id } })
        time("a View's length", read = { db, _ -> "${db.countEpisodes(View("v", "v", ViewFilter(played = PlayedFilter.Unplayed, maxDuration = 1800.0), ViewSort.PublishedDesc, null), Now)}" })
        time("open, and the first list", read = { db, round ->
            // Its own connections, as after a start.
            val lent = db.portable != null
            LocalDatabase(work.resolve(if (lent) "lent.sqlite" else "kotlin.sqlite").toString()).use { fresh ->
                PortableLibrary.attach(fresh, null as String?, keep = lent)
                try { fresh.listPaged(View("v", "v", ViewFilter(played = PlayedFilter.Unplayed), ViewSort.PublishedDesc, null), Now + round, Page).text() } finally { fresh.portable?.close() }
            }
        })
    }
}
