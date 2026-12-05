package app.parabole.shared

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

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
            vm.loadMore()
            val all = vm.state.awaitFirst { it.channels.size == 130 && !it.loading }
            assertEquals(130, all.channels.map { it.id }.toSet().size)
            vm.loadMore()
            assertEquals(130, vm.state.value.channels.size)
        }
    }

    @Test
    fun switchingCategoryReplacesTheList() {
        TestCore().use { t ->
            t.addFixtureSource()
            val vm = LiveViewModel(t.repo, t.scope)
            val first = vm.state.awaitFirst { it.channels.isNotEmpty() }
            val sports = first.categories.first { it.name == "Sports" }
            vm.selectCategory(sports.key)
            val s = vm.state.awaitFirst { it.selectedKey == sports.key && !it.loading && it.channels.size == 20 }
            assertEquals(20L, s.total)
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
            vm.state.awaitFirst { st -> st.channels.first { it.id == target.id }.favorite }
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

    @Test
    fun neighborWrapsInsideTheLoadedList() {
        TestCore().use { t ->
            t.addFixtureSource()
            val vm = LiveViewModel(t.repo, t.scope)
            val rows = vm.state.awaitFirst { it.channels.size == 100 }.channels
            assertEquals(rows[1].id, vm.neighbor(rows[0].id, 1))
            assertEquals(rows.last().id, vm.neighbor(rows[0].id, -1))
            assertEquals(null, vm.neighbor(-5, 1))
        }
    }
}
