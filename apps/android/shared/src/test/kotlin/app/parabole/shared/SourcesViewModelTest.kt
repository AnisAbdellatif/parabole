package app.parabole.shared

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

class SourcesViewModelTest {
    @Test
    fun addThenRefreshShowsTheSourceNotRefreshing() {
        TestCore().use { t ->
            val vm = SourcesViewModel(t.repo, t.scope)
            t.addFixtureSource()
            val s = vm.state.awaitFirst { st -> st.sources.size == 1 && st.sources.none { it.refreshing } && st.sources[0].refreshedAgo != null }
            assertEquals("Fixture", s.sources[0].name)
            assertTrue(s.loaded)
            assertEquals(null, s.error)
        }
    }

    @Test
    fun pasteShowsStatusLineWithoutThePassword() {
        TestCore().use { t ->
            val vm = SourcesViewModel(t.repo, t.scope)
            vm.onPaste("http://127.0.0.1:1/get.php?username=bob&password=zzSecretPw99&type=m3u")
            val s = vm.state.awaitFirst { it.pasteStatus != null }
            assertNotNull(s.pasteKind)
            assertFalse(s.toString().contains("zzSecretPw99"))
        }
    }

    @Test
    fun xtreamPasswordNeverReachesStateOrSourceItem() {
        TestCore().use { t ->
            val vm = SourcesViewModel(t.repo, t.scope)
            val logged = StringBuilder()
            PLog.sink = { logged.append(it) }
            try {
                vm.add("http://127.0.0.1:1/get.php?username=bob&password=zzSecretPw99&type=m3u", "")
                val s = vm.state.awaitFirst { st -> st.sources.size == 1 && st.sources.none { it.refreshing } && st.error != null }
                assertEquals("127.0.0.1", s.sources[0].name)
                val everything = s.toString() + s.sources[0] + logged + (s.error ?: "")
                assertFalse(everything, everything.contains("zzSecretPw99"))
                assertFalse(t.core.sources().toString().contains("zzSecretPw99"))
            } finally {
                PLog.sink = null
            }
        }
    }

    @Test
    fun deleteRemovesTheSource() {
        TestCore().use { t ->
            val vm = SourcesViewModel(t.repo, t.scope)
            val id = t.addFixtureSource()
            vm.state.awaitFirst { it.sources.size == 1 }
            vm.delete(id)
            vm.state.awaitFirst { it.sources.isEmpty() }
        }
    }
}
