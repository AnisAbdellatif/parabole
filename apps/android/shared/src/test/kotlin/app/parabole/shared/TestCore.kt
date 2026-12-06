package app.parabole.shared

import app.parabole.bridge.EventBus
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.asCoroutineDispatcher
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import uniffi.parabole_ffi.CoreConfig
import uniffi.parabole_ffi.ParaboleCore
import uniffi.parabole_ffi.Platform
import uniffi.parabole_ffi.SourceDraft
import uniffi.parabole_ffi.SourceKindItem
import java.io.File
import java.nio.file.Files

/** A real core on the host library in a temp dir, plus the repository over it. */
class TestCore : AutoCloseable {
    val dir: File = Files.createTempDirectory("parabole-test").toFile()
    val bus = EventBus()
    val core: ParaboleCore = ParaboleCore.open(
        CoreConfig(File(dir, "data").absolutePath, File(dir, "cache").absolutePath, Platform.ANDROID_TV, "test"),
        bus,
    )
    val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    val mainScope = CoroutineScope(SupervisorJob() + java.util.concurrent.Executors.newSingleThreadExecutor().asCoroutineDispatcher())
    val repo = CoreRepository({ core }, bus.events, Dispatchers.IO)

    /** 130 "News" channels (1-130), 20 "Sports" channels (131-150) and one movie. */
    fun fixtureM3u(news: Int = 130): File {
        val sb = StringBuilder("#EXTM3U\n")
        for (n in 1..(news + 20)) {
            val group = if (n <= news) "News" else "Sports"
            sb.append("#EXTINF:-1 tvg-id=\"c$n\" tvg-chno=\"$n\" tvg-logo=\"http://127.0.0.1:1/l$n.png\" group-title=\"$group\",Channel $n\n")
            sb.append("http://127.0.0.1:18099/live/c$n.m3u8\n")
        }
        sb.append("#EXTINF:-1 tvg-id=\"m1\" group-title=\"Movies\",Film One\nhttp://127.0.0.1:18099/movie/m1.mp4\n")
        return File(dir, "list.m3u").also { it.writeText(sb.toString()) }
    }

    /** Adds the fixture as a file source and waits for its first refresh. */
    fun addFixtureSource(news: Int = 130): Long {
        val id = core.addSource(SourceDraft("Fixture", SourceKindItem.M3U_FILE, fixtureM3u(news).absolutePath, "", "", null))
        waitFor { core.sources().any { it.id == id && it.refreshedAgo != null && !it.refreshing } }
        return id
    }

    fun waitFor(timeoutMs: Long = 15_000, cond: () -> Boolean) {
        val end = System.currentTimeMillis() + timeoutMs
        while (!cond()) {
            check(System.currentTimeMillis() < end) { "timed out" }
            Thread.sleep(25)
        }
    }

    override fun close() {
        scope.cancel()
        mainScope.cancel()
        core.shutdown()
        dir.deleteRecursively()
    }
}

fun <T> Flow<T>.awaitFirst(timeoutMs: Long = 15_000, predicate: (T) -> Boolean): T =
    runBlocking { withTimeout(timeoutMs) { first(predicate) } }

/** First live channel ids of the first category, in list order. */
fun TestCore.liveIds(source: Long): List<Long> {
    val cat = core.categories(source, uniffi.parabole_ffi.MediaKind.LIVE).first()
    return core.streams(source, uniffi.parabole_ffi.MediaKind.LIVE, cat.key, 0, 200).rows.map { it.id }
}

fun TestCore.movieId(source: Long): Long {
    val cat = core.categories(source, uniffi.parabole_ffi.MediaKind.MOVIE).first()
    return core.streams(source, uniffi.parabole_ffi.MediaKind.MOVIE, cat.key, 0, 10).rows.first().id
}
