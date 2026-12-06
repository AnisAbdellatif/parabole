package app.parabole.shared

import java.util.concurrent.atomic.AtomicInteger
import kotlinx.coroutines.flow.emptyFlow
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.parabole_ffi.MediaKind

class LiveViewModelTest {
    @Test
    fun loadsCategoriesAndPagesByHundred() {
        TestCore().use { t ->
            t.addFixtureSource()
            val vm = LiveViewModel(t.repo, t.scope)
            val s = vm.state.awaitFirst { it.loaded && it.channels.isNotEmpty() && !it.loading }
            assertEquals(setOf("News", "Sports"), s.categories.map { it.name }.toSet())
            assertEquals(130L, s.total)
            assertEquals(100, s.channels.size)
            runBlocking { vm.loadAdjacent(s, before = false) }
            val all = vm.state.value
            assertEquals(130, all.channels.map { it.id }.toSet().size)
            runBlocking { vm.loadAdjacent(all, before = false) }
            assertEquals(all, vm.state.value)
        }
    }

    @Test
    fun deepJumpFetchesOnePageAndAdjacentPagingKeepsAbsolutePositions() = runBlocking {
        TestCore().use { t ->
            t.addFixtureSource(news = 5_237)
            val reads = AtomicInteger()
            val vm = LiveViewModel(CoreRepository({ reads.incrementAndGet(); t.core }, emptyFlow()), t.scope)
            val first = vm.state.awaitFirst { it.channels.isNotEmpty() && !it.loading }
            reads.set(0)

            val id = vm.ensureLoaded(4_999)
            val jumped = vm.state.value
            assertEquals(1, reads.get())
            assertEquals(4_900L, jumped.windowStart)
            assertEquals(100, jumped.channels.size)
            assertEquals("Channel 5000", jumped.channels.last().name)
            assertEquals(jumped.channels.last().id, id)
            assertEquals(5_000L, jumped.channelNumber(jumped.channels.lastIndex))

            assertEquals(id, vm.ensureLoaded(4_999))
            assertNull(vm.ensureLoaded(5_237))
            assertNull(vm.ensureLoaded(-1))
            vm.loadAdjacent(first, before = false)
            assertEquals(1, reads.get())
            assertEquals(jumped, vm.state.value)

            vm.loadAdjacent(jumped, before = true)
            val prepended = vm.state.value
            assertEquals(4_800L, prepended.windowStart)
            assertEquals("Channel 4900", prepended.channelAt(4_899)?.name)
            assertEquals(id, prepended.channelAt(4_999)?.id)
            vm.loadAdjacent(jumped, before = true)
            assertEquals(2, reads.get())

            vm.loadAdjacent(jumped, before = false)
            val extended = vm.state.value
            assertEquals("Channel 5001", extended.channelAt(5_000)?.name)
            assertEquals(300, extended.channels.map { it.id }.toSet().size)
            vm.loadAdjacent(jumped, before = false)
            assertEquals(3, reads.get())

            vm.lastFocusedId = id
            vm.reloadNow()
            val reloaded = vm.state.awaitFirst { it.windowId != extended.windowId && !it.loading }
            assertEquals(4_800L, reloaded.windowStart)
            assertEquals(id, reloaded.channelAt(4_999)?.id)
            vm.toggleFavorite(id!!)
            val toggled = vm.state.awaitFirst { it.windowId != reloaded.windowId && !it.loading }
            assertEquals(4_800L, toggled.windowStart)
            assertEquals(true, toggled.channelAt(4_999)?.favorite)

            val sports = first.categories.first { it.name == "Sports" }
            vm.selectCategory(sports.key)
            val switched = vm.state.awaitFirst { it.selectedKey == sports.key && it.loaded && !it.loading }
            assertEquals(0L, switched.windowStart)
            assertEquals(20, switched.channels.size)
            val beforeStale = reads.get()
            vm.loadAdjacent(toggled, before = true)
            assertNull(vm.ensureLoaded(0, toggled.windowId))
            assertEquals(beforeStale, reads.get())
            assertEquals(switched, vm.state.value)
        }
    }

    @Test
    fun neighborFollowsCategoryAcrossArtificialAndTrueEdges() = runBlocking {
        TestCore().use { t ->
            t.addFixtureSource(news = 537)
            val vm = LiveViewModel(t.repo, t.scope)
            val first = vm.state.awaitFirst { it.channels.size == 100 && !it.loading }
            val stopping = vm.ensureLoaded(400)!!
            val previous = vm.neighbor(stopping, -1)
            assertEquals("Channel 400", vm.state.value.channelAt(399)?.name)
            assertEquals(vm.state.value.channelAt(399)?.id, previous)
            assertEquals(stopping, vm.neighbor(previous!!, 1))

            val last = vm.ensureLoaded(536)!!
            assertEquals(37, vm.state.value.channels.size)
            assertEquals(first.channels.first().id, vm.neighbor(last, 1))
            assertEquals(last, vm.neighbor(first.channels.first().id, -1))
            assertEquals(last, vm.state.value.channelAt(536)?.id)
            assertNull(vm.neighbor(-5, 1))
        }
    }

    @Test
    fun favoriteWindowClampsToLastPageOnDeletion() = runBlocking {
        TestCore().use { t ->
            val source = t.addFixtureSource()
            t.liveIds(source).take(101).forEach { t.core.setFavorite(it, true) }
            val vm = LiveViewModel(t.repo, t.scope)
            vm.state.awaitFirst { it.channels.isNotEmpty() && !it.loading }
            vm.selectCategory(FAVORITES_KEY)
            val first = vm.state.awaitFirst { it.selectedKey == FAVORITES_KEY && it.channels.size == 100 && !it.loading }
            val last = vm.neighbor(first.channels.last().id, 1)!!
            assertEquals(100L, vm.state.value.windowStart)
            assertEquals(101L, vm.state.value.channelNumber(0))
            assertEquals(first.channels.first().id, vm.neighbor(last, 1))
            assertEquals(last, vm.neighbor(first.channels.first().id, -1))
            vm.toggleFavorite(last)
            val clamped = vm.state.awaitFirst { it.total == 100L && !it.loading }
            assertEquals(0L, clamped.windowStart)
            assertEquals(first.channels.map { it.id }, clamped.channels.map { it.id })
        }
    }

    @Test
    fun recentNeighborFollowsHistoryRatherThanProviderOrder() = runBlocking {
        TestCore().use { t ->
            val source = t.addFixtureSource()
            val ids = t.liveIds(source)
            for ((i, id) in listOf(ids[5], ids[17]).withIndex()) {
                t.core.play(id)
                t.waitFor { t.core.recent(MediaKind.LIVE, 10).size == i + 1 }
            }
            val vm = LiveViewModel(t.repo, t.scope)
            vm.state.awaitFirst { it.recentCount == 2L && !it.loading }
            vm.selectCategory(RECENT_KEY)
            val recent = vm.state.awaitFirst { it.selectedKey == RECENT_KEY && !it.loading }
            val (first, last) = recent.channels.map { it.id }
            assertEquals(setOf(ids[5], ids[17]), setOf(first, last))
            assertEquals(last, vm.neighbor(first, 1))
            assertEquals(first, vm.neighbor(last, 1))
        }
    }

    @Test
    fun reloadClampsAfterCategoryShrinks() = runBlocking {
        TestCore().use { t ->
            val source = t.addFixtureSource(news = 537)
            val vm = LiveViewModel(t.repo, t.scope)
            val first = vm.state.awaitFirst { it.channels.size == 100 && !it.loading }
            val oldLast = vm.ensureLoaded(536)
            val before = vm.state.value
            t.fixtureM3u(news = 230)
            t.core.refresh(source)
            val clamped = vm.state.awaitFirst { it.total == 230L && !it.loading }
            assertEquals(first.selectedKey, clamped.selectedKey)
            assertEquals(200L, clamped.windowStart)
            assertEquals(30, clamped.channels.size)
            assertEquals("Channel 230", clamped.channels.last().name)
            assertEquals(230L, clamped.channelNumber(clamped.channels.lastIndex))
            assertTrue(clamped.windowId > before.windowId)
            assertTrue(clamped.channels.none { it.id == oldLast })
            assertEquals(230L, t.core.streams(source, MediaKind.LIVE, first.selectedKey!!, 0, 1).total)
        }
    }

    @Test
    fun favoriteToggleSurvivesReload() {
        TestCore().use { t ->
            t.addFixtureSource()
            val vm = LiveViewModel(t.repo, t.scope)
            val target = vm.state.awaitFirst { it.channels.isNotEmpty() && !it.loading }.channels[3]
            assertFalse(target.favorite)
            vm.toggleFavorite(target.id)
            vm.state.awaitFirst { it.favoritesCount == 1L && !it.loading }
            val fresh = LiveViewModel(t.repo, t.scope)
            val s = fresh.state.awaitFirst { st -> st.channels.any { it.id == target.id && it.favorite } }
            assertTrue(s.channels.first { it.id == target.id }.favorite)
            fresh.selectCategory(FAVORITES_KEY)
            val favs = fresh.state.awaitFirst { it.selectedKey == FAVORITES_KEY && !it.loading && it.loaded && it.channels.size == 1 }
            assertEquals(target.id, favs.channels[0].id)
            fresh.toggleFavorite(target.id)
            fresh.state.awaitFirst { it.selectedKey == FAVORITES_KEY && !it.loading && it.channels.isEmpty() }
        }
    }
}
