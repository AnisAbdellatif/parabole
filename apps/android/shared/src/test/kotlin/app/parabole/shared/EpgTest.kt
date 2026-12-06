package app.parabole.shared

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.parabole_ffi.CategoryItem
import uniffi.parabole_ffi.NowNextItem
import uniffi.parabole_ffi.ProgrammeItem

class EpgTest {
    private fun p(title: String, s: Long, e: Long, d: String? = null) = ProgrammeItem(title, s, e, d)

    @Test
    fun slotPicksAiringAndNextProgramme() {
        val sched = listOf(p("B", 2000, 3000), p("A", 1000, 2000, "about A"), p("C", 3000, 4000))
        val slot = slotFrom(null, sched, 1500)
        assertEquals("A", slot.nowTitle)
        assertEquals("B", slot.nextTitle)
        assertEquals(2000L, slot.nextStart)
        assertEquals("about A", slot.description)
        assertEquals(0.5f, slot.progress(1500)!!, 0.001f)
    }

    @Test
    fun slotFallsBackToTitlesFromNowNextWhenScheduleIsEmpty() {
        val slot = slotFrom(NowNextItem(1, "Live show", "Later show"), emptyList(), 100)
        assertEquals("Live show", slot.nowTitle)
        assertEquals("Later show", slot.nextTitle)
        assertNull(slot.progress(100))
    }

    @Test
    fun gapBeforeNextProgrammeLeavesNowEmpty() {
        val slot = slotFrom(null, listOf(p("Late", 5000, 6000)), 100)
        assertNull(slot.nowTitle)
        assertEquals("Late", slot.nextTitle)
    }

    @Test
    fun cacheAsksOnlyForMissingOrStaleIds() {
        var now = 1000L
        val cache = EpgCache { now }
        assertEquals(listOf(1L, 2L), cache.missing(listOf(1, 2)))
        cache.put(mapOf(1L to slotFrom(null, listOf(p("A", 900, 1100)), now), 2L to EpgSlot(fetchedAt = now)))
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
