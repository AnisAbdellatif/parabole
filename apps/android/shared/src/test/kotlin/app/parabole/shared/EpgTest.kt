package app.parabole.shared

import com.sun.net.httpserver.HttpServer
import java.net.InetSocketAddress
import java.time.Instant
import java.time.ZoneOffset
import java.time.format.DateTimeFormatter
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.parabole_ffi.CategoryItem
import uniffi.parabole_ffi.SourceDraft
import uniffi.parabole_ffi.SourceKindItem

class EpgTest {
    @Test
    fun progressNeedsCurrentProgrammeTimes() {
        assertEquals(0.5f, EpgSlot(nowStart = 1000, nowEnd = 2000).progress(1500)!!, 0.001f)
        assertNull(EpgSlot(nextTitle = "Later show").progress(1500))
    }

    @Test
    fun repositoryMapsProgrammesAndNegativeEntriesFromNativeBatch() = runBlocking {
        val now = Instant.now().epochSecond
        val xmlTime = DateTimeFormatter.ofPattern("uuuuMMddHHmmss Z").withZone(ZoneOffset.UTC)
        fun time(offset: Long) = xmlTime.format(Instant.ofEpochSecond(now + offset))
        val xml = """
            <tv>
              <channel id="ch1"><display-name>Channel 1</display-name></channel>
              <programme channel="ch1" start="${time(-600)}" stop="${time(600)}"><title>A</title><desc>About A</desc></programme>
              <programme channel="ch1" start="${time(600)}" stop="${time(1200)}"><title>B</title></programme>
            </tv>
        """.trimIndent().toByteArray()
        val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
        server.createContext("/guide.xml") { exchange ->
            exchange.sendResponseHeaders(200, xml.size.toLong())
            exchange.responseBody.use { it.write(xml) }
        }
        server.start()
        try {
            TestCore().use { t ->
                val list = t.fixtureM3u()
                list.writeText(list.readText()
                    .replaceFirst("#EXTM3U", "#EXTM3U url-tvg=\"http://127.0.0.1:${server.address.port}/guide.xml\"")
                    .replaceFirst("tvg-id=\"c1\"", "tvg-id=\"ch1\""))
                val source = t.core.addSource(SourceDraft("Fixture", SourceKindItem.M3U_FILE, list.absolutePath, "", "", null))
                t.waitFor { t.core.sources().any { it.id == source && it.refreshedAgo != null && !it.refreshing } }
                val (first, second) = t.liveIds(source)
                t.waitFor { t.core.nowNext(listOf(first)).single().now == "A" }
                assertEquals(
                    mapOf(first to EpgSlot("A", now - 600, now + 600, "B", now + 600, "About A", now), second to EpgSlot(fetchedAt = now)),
                    t.repo.epgSlots(listOf(first, second), now),
                )
            }
        } finally {
            server.stop(0)
        }
    }

    @Test
    fun cacheAsksOnlyForMissingOrStaleIds() {
        var now = 1000L
        val cache = EpgCache { now }
        assertEquals(listOf(1L, 2L), cache.missing(listOf(1, 2)))
        cache.put(mapOf(1L to EpgSlot(nowEnd = 1100, fetchedAt = now), 2L to EpgSlot(fetchedAt = now)))
        assertEquals(emptyList<Long>(), cache.missing(listOf(1, 2)))
        now = 1150
        assertEquals(listOf(1L), cache.missing(listOf(1, 2)))
        now = 1400
        assertEquals(listOf(1L, 2L), cache.missing(listOf(1, 2)))
        cache.clear()
        assertTrue(cache.snapshot().isEmpty())
    }

    @Test
    fun cacheStaysBoundedAcrossVisibleBatches() {
        val cache = EpgCache { 1000 }
        val slot = EpgSlot(fetchedAt = 1000)
        var peak = 0
        for (ids in (1L..4096L).chunked(60)) {
            cache.put(cache.missing(ids).associateWith { slot })
            assertTrue(cache.missing(ids).isEmpty())
            peak = maxOf(peak, cache.snapshot().size)
        }
        assertEquals(256, cache.snapshot().size)
        assertEquals(256, peak)
    }

    @Test
    fun cacheKeepsAccessedSlotsAndRefetchesEvictedSlots() {
        val cache = EpgCache { 1000 }
        val slot = EpgSlot(fetchedAt = 1000)
        cache.put((1L..260L).associateWith { slot })
        val before = cache.snapshot()
        assertThrows(UnsupportedOperationException::class.java) {
            (before as MutableMap).clear()
        }
        assertTrue(cache.missing(listOf(5L)).isEmpty())

        cache.put(mapOf(261L to slot))
        val need = cache.missing(listOf(5L, 6L))
        assertEquals(listOf(6L), need)
        cache.put(need.associateWith { slot })
        assertTrue(cache.missing(listOf(5L, 6L, 261L)).isEmpty())

        cache.clear()
        assertEquals((5L..260L).toSet(), before.keys)
        assertTrue(cache.snapshot().isEmpty())
    }

    @Test
    fun typeAheadBuildsNumbersAndRestartsAfterSilence() {
        val t = TypeAhead(1000)
        assertEquals(1, t.push(1, 0))
        assertEquals(12, t.push(2, 500))
        assertEquals("12", t.pending(900))
        assertEquals(3, t.push(3, 2000))
        assertEquals("", t.pending(4000))
        t.reset()
        assertEquals(7, t.push(7, 4100))
    }

    @Test
    fun typeAheadCapsAtFiveDigits() {
        val t = TypeAhead(10_000)
        var n = 0
        for (i in 1..6) n = t.push(i % 10, i.toLong())
        assertEquals(6, n)
    }

    @Test
    fun groupsStartWithFavoritesAndRecent() {
        val groups = buildGroups(listOf(CategoryItem("n", "News", 12)), 3, 5, "Fav", "Recent")
        assertEquals(listOf("Fav", "Recent", "News"), groups.map { it.name })
        assertEquals(listOf(3L, 5L, 12L), groups.map { it.count })
        assertFalse(groups.drop(2).any { it.key == FAVORITES_KEY || it.key == RECENT_KEY })
    }

    @Test
    fun visibleRowsGetAnEpgSlotAfterTheDebounceAndOnlyOnce() {
        TestCore().use { t ->
            t.addFixtureSource()
            val vm = LiveViewModel(t.repo, t.scope, debounceMs = 20)
            val rows = vm.state.awaitFirst { it.channels.size == 100 }.channels
            val ids = rows.take(5).map { it.id }
            vm.onVisible(ids)
            val s = vm.state.awaitFirst { st -> ids.all { it in st.epg } }
            assertEquals(5, s.epg.size)
            vm.onVisible(ids)
            Thread.sleep(150)
            assertEquals(s.epg, vm.state.value.epg)
        }
    }

    @Test
    fun ensureLoadedPagesUntilTheIndexExists() {
        TestCore().use { t ->
            t.addFixtureSource()
            val vm = LiveViewModel(t.repo, t.scope)
            vm.state.awaitFirst { it.channels.size == 100 }
            val ok = kotlinx.coroutines.runBlocking { vm.ensureLoaded(120) }
            assertTrue(ok)
            assertEquals(130, vm.state.value.channels.size)
            assertFalse(kotlinx.coroutines.runBlocking { vm.ensureLoaded(500) })
        }
    }

    @Test
    fun recentGroupCountsWatchedChannels() {
        TestCore().use { t ->
            val src = t.addFixtureSource()
            val vm = LiveViewModel(t.repo, t.scope)
            val s = vm.state.awaitFirst { it.loaded && it.channels.isNotEmpty() }
            assertEquals(0L, s.favoritesCount)
            t.core.setFavorite(t.liveIds(src)[0], true)
            vm.reloadNow()
            vm.state.awaitFirst { it.favoritesCount == 1L }
            vm.selectCategory(RECENT_KEY)
            val r = vm.state.awaitFirst { it.selectedKey == RECENT_KEY && it.loaded && !it.loading }
            assertEquals(0, r.channels.size)
        }
    }
}
