package app.parabole.shared

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Test

class PlayerUiLogicTest {
    @Test fun errorsNeverContainUrls() {
        val raw = "HTTP 403 for http://host.example:8080/live/user/secret/1.ts"
        val text = friendlyError(raw)
        assertFalse("http" in text || "secret" in text || "host" in text)
        assertEquals("The provider refused access. Check the source's account.", text)
    }

    @Test fun errorMapping() {
        assertEquals("This channel is not available right now.", friendlyError("HTTP 404"))
        assertEquals("Cannot reach the stream. Check the connection.", friendlyError("ERROR_CODE_IO_NETWORK_CONNECTION_FAILED"))
        assertEquals("This device cannot play this video format.", friendlyError("ERROR_CODE_DECODING_FAILED"))
        assertEquals("Playback failed.", friendlyError(null))
        assertEquals("Playback failed.", friendlyError("ERROR_CODE_FOO_BAR"))
        assertEquals("The stream stopped and could not be reopened", friendlyError("The stream stopped and could not be reopened"))
        assertEquals("The provider's server had a problem. Try again shortly.", friendlyError("status 503"))
    }

    @Test fun quality() {
        assertNull(qualityLabel(0, 0))
        assertEquals("SD", qualityLabel(720, 576))
        assertEquals("HD", qualityLabel(1280, 720))
        assertEquals("FHD", qualityLabel(1920, 1080))
        assertEquals("4K", qualityLabel(3840, 2160))
    }

    @Test fun backClosesTopmostFirst() {
        assertEquals(Overlay.QUICK, Overlay.AUDIO.afterBack())
        assertEquals(Overlay.QUICK, Overlay.SUBTITLES.afterBack())
        assertEquals(Overlay.NONE, Overlay.QUICK.afterBack())
        assertEquals(Overlay.NONE, Overlay.PANEL.afterBack())
        assertEquals(Overlay.NONE, Overlay.INFO.afterBack())
    }

    @Test fun panelStartAndSpeed() {
        assertEquals(2, panelStart(listOf(5L, 6L, 7L), 7L))
        assertEquals(0, panelStart(listOf(5L, 6L, 7L), 99L))
        assertEquals(0, panelStart(emptyList(), null))
        assertEquals(1.25f, nextSpeed(1f))
        assertEquals(1f, nextSpeed(0.75f))
        assertEquals(1f, nextSpeed(3f))
    }
}
