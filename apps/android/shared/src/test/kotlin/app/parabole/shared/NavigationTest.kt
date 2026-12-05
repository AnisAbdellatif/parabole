package app.parabole.shared

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Test

class NavigationTest {
    @Test
    fun startsOnLiveOnlyWithSourcesAndALastChannel() {
        assertEquals(Destination.LIVE, startDestination(true, 5))
        assertEquals(Destination.HOME, startDestination(true, null))
        assertEquals(Destination.HOME, startDestination(false, 5))
    }

    @Test
    fun backGoesHomeThenExits() {
        assertEquals(Destination.HOME, backTarget(Destination.LIVE))
        assertEquals(Destination.HOME, backTarget(Destination.SETTINGS))
        assertNull(backTarget(Destination.HOME))
    }

    @Test
    fun settingsRoundTripAndDefaultOff() {
        val store = InMemorySettings()
        val s = AppSettings(store)
        assertFalse(s.resumeLast.value)
        assertNull(s.lastChannel)
        s.setResumeLast(true)
        s.lastChannel = 42
        val again = AppSettings(store)
        assertEquals(true, again.resumeLast.value)
        assertEquals(42L, again.lastChannel)
        again.lastChannel = null
        assertNull(again.lastChannel)
    }
}

class UiTextTest {
    @Test
    fun initials() {
        assertEquals("SS", initialsOf("Sky Sports News"))
        assertEquals("B", initialsOf("bbc"))
        assertEquals("?", initialsOf("  "))
        assertEquals("1H", initialsOf("1 HD"))
    }

    @Test
    fun onlyHttpUrlsAreFetched() {
        assertEquals(true, isHttpUrl("https://a/b.png"))
        assertEquals(true, isHttpUrl("HTTP://a/b.png"))
        assertEquals(false, isHttpUrl("file:///etc/passwd"))
        assertEquals(false, isHttpUrl("content://x"))
    }

    @Test
    fun clockAndDuration() {
        assertEquals("01:30", clockText(5400, 0))
        assertEquals("02:30", clockText(5400, 3600))
        assertEquals("23:30", clockText(1800, -3600))
        assertEquals("1:05:09", durationText(3909.0))
        assertEquals("5:09", durationText(309.4))
    }
}
