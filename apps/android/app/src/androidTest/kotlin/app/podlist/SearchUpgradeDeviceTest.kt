package app.podlist

import android.util.Log
import androidx.test.platform.app.InstrumentationRegistry
import app.podlist.data.SearchUpgradeBenchmark
import java.nio.file.Files
import org.junit.Assume.assumeTrue
import org.junit.Test

class SearchUpgradeDeviceTest {
    @Test
    fun upgradePopulatedLibrary() {
        val args = InstrumentationRegistry.getArguments()
        assumeTrue(args.getString("podlistUpgradeBenchmark") == "true")
        val files = InstrumentationRegistry.getInstrumentation().targetContext.filesDir
        for (count in listOf(90_000, 1_000_000)) {
            check(files.usableSpace > 1_500_000_000) { "Insufficient storage for the upgrade benchmark" }
            val directory = Files.createTempDirectory(files.toPath(), "search-upgrade")
            try {
                SearchUpgradeBenchmark.run(directory, count) { Log.i("PodListUpgrade", it) }
            } finally {
                directory.toFile().deleteRecursively()
            }
        }
    }
}
