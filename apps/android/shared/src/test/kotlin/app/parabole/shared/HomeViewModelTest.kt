package app.parabole.shared

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class HomeViewModelTest {
    @Test
    fun emptyUntilSomethingIsWatchedOrStarred() {
        TestCore().use { t ->
            t.addFixtureSource()
            val vm = HomeViewModel(t.repo, t.scope)
            val s = vm.state.awaitFirst { it.loaded }
            assertTrue(s.isEmpty)
        }
    }

    @Test
    fun favoritesShelfFollowsTheDatabaseAndNoPasswordLeaks() {
        TestCore().use { t ->
            val src = t.addFixtureSource()
            val id = t.liveIds(src)[2]
            t.core.setFavorite(id, true)
            val vm = HomeViewModel(t.repo, t.scope)
            val s = vm.state.awaitFirst { it.favorites.isNotEmpty() }
            assertEquals(listOf(id), s.favorites.map { it.id })
            assertFalse(s.isEmpty)
            assertFalse(s.toString().contains("password"))
            t.core.setFavorite(id, false)
            vm.refresh()
            vm.state.awaitFirst { it.favorites.isEmpty() }
        }
    }
}
