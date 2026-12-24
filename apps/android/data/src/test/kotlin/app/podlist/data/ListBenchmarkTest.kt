package app.podlist.data

import java.nio.file.Files
import java.nio.file.Path
import kotlin.test.Test
import org.junit.jupiter.api.io.TempDir

class ListBenchmarkTest {
    /**
     * Kotlin and Rust give the same lists. With PODLIST_LIST_BENCH=<folder> it also times them, on
     * PODLIST_LIST_BENCH_EPISODES Episodes in PODLIST_LIST_BENCH_ROUNDS rounds.
     */
    @Test
    fun bothEnginesListTheSame(@TempDir directory: Path) {
        val kept = System.getenv("PODLIST_LIST_BENCH")?.let { Files.createDirectories(Path.of(it)) }
        val count = System.getenv("PODLIST_LIST_BENCH_EPISODES")?.toInt() ?: if (kept == null) 2_000 else 100_000
        val rounds = System.getenv("PODLIST_LIST_BENCH_ROUNDS")?.toInt() ?: if (kept == null) 1 else 9
        val lines = ArrayList<String>()
        ListBenchmark.run(kept ?: directory, count, rounds, System.getenv("PODLIST_LIST_BENCH_ONLY")) { lines += it; println(it) }
        kept?.resolve("last-run.txt")?.let { Files.write(it, lines) }
    }
}
