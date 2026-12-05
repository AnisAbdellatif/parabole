package app.parabole.shared

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class SearchGuideTest {
    @Test
    fun searchFindsChannelsAndShortQueriesClear() {
        TestCore().use { t ->
            t.addFixtureSource()
            val vm = SearchViewModel(t.repo, t.scope, debounceMs = 20)
            vm.onQuery("Channel 1")
            val hit = vm.state.awaitFirst { it.rows.isNotEmpty() && !it.searching }
            assertTrue(hit.rows.all { "1" in it.name })
            vm.onQuery("x")
            val cleared = vm.state.awaitFirst { it.rows.isEmpty() }
            assertFalse(cleared.searching)
            assertFalse(cleared.noResults)
        }
    }

    @Test
    fun lateResultsOfAnOlderQueryAreDropped() {
        TestCore().use { t ->
            t.addFixtureSource()
            val vm = SearchViewModel(t.repo, t.scope, debounceMs = 20)
            vm.onQuery("Channel 1")
            vm.onQuery("zzzzqq")
            val s = vm.state.awaitFirst { !it.searching && it.query == "zzzzqq" }
            assertTrue(s.rows.isEmpty())
            assertTrue(s.noResults)
        }
    }

    @Test
    fun guideLoadsRowsAndShiftsTheWindowWithoutLeakingCredentials() {
        TestCore().use { t ->
            val src = t.addFixtureSource()
            val vm = GuideViewModel(t.repo, t.scope)
            vm.open(src, null)
            val first = vm.state.awaitFirst { it.loaded && it.rows.isNotEmpty() }
            assertTrue(first.ticks.isNotEmpty())
            assertEquals(0L, first.laterHours)
            vm.shiftLater(3)
            vm.state.awaitFirst { it.laterHours == 3L && it.loaded && !it.loading }
            vm.shiftLater(-100)
            vm.state.awaitFirst { it.laterHours == 0L && !it.loading }
            assertFalse(vm.state.value.toString().contains("password"))
            assertFalse(vm.state.value.toString().contains("http"))
        }
    }

    @Test
    fun guideWithoutSourceIsLoadedAndEmpty() {
        TestCore().use { t ->
            val vm = GuideViewModel(t.repo, t.scope)
            vm.open(null, null)
            assertTrue(vm.state.value.loaded && vm.state.value.rows.isEmpty())
        }
    }
}
