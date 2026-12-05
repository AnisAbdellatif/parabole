package app.parabole.shared

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.parabole_ffi.PlayerState
import uniffi.parabole_ffi.TrackKindItem

class TrackIdMapTest {
    private val a = TrackKindItem.AUDIO
    private val s = TrackKindItem.SUB

    @Test fun coreIdsAreStableOrdinalsAndMapBackToEngineIds() {
        val m = TrackIdMap()
        val items = m.items(listOf(EngineTrack(a, 7, "eng", "Main", true), EngineTrack(a, 9, "fra", null, false), EngineTrack(s, 2, "ger", "", false)))
        assertEquals(listOf(1L, 2L, 3L), items.map { it.id })
        assertEquals(listOf("en", "fr", "de"), items.map { it.lang })
        assertNull(items[2].title)
        assertEquals(9L, m.engineId(a, 2))
        assertEquals(2L, m.engineId(s, 3))
        assertNull(m.engineId(a, 3))
        assertNull(m.engineId(a, null))
        assertNull(m.engineId(a, 99))
    }

    @Test fun rebuildReplacesTheOldMapping() {
        val m = TrackIdMap()
        m.items(listOf(EngineTrack(a, 5, null, null, true)))
        m.items(listOf(EngineTrack(a, 6, null, null, true), EngineTrack(a, 8, null, null, false)))
        assertEquals(8L, m.engineId(a, 2))
        assertEquals(6L, m.engineId(a, 1))
    }

    @Test fun languagesNormalizeToOneForm() {
        assertEquals("en", normalizeLang("eng"))
        assertEquals("en", normalizeLang("en-US"))
        assertEquals("fr", normalizeLang("FRA"))
        assertEquals("zz", normalizeLang("zz"))
        assertEquals("xyz", normalizeLang("xyz"))
        assertNull(normalizeLang("und"))
        assertNull(normalizeLang(""))
        assertNull(normalizeLang(null))
    }
}

class TickMapperTest {
    private fun snap(phase: Phase = Phase.READY, paused: Boolean = false, pos: Long = 5_000, dur: Long? = 60_000, live: Boolean = false, error: String? = null) =
        EngineSnapshot(phase, paused, pos, dur, live, error)

    @Test fun statesMap() {
        assertEquals(PlayerState.Playing, snap().toTickReport().state)
        assertEquals(PlayerState.Paused, snap(paused = true).toTickReport().state)
        assertEquals(PlayerState.Loading, snap(Phase.LOADING).toTickReport().state)
        assertEquals(PlayerState.Ended, snap(Phase.ENDED).toTickReport().state)
        assertEquals(PlayerState.Failed("X"), snap(error = "X").toTickReport().state)
        assertEquals(PlayerState.Failed("X"), snap(Phase.ENDED, error = "X").toTickReport().state)
    }

    @Test fun unknownOrLiveDurationIsNull() {
        assertNull(snap(dur = null).toTickReport().durationS)
        assertNull(snap(dur = 0).toTickReport().durationS)
        assertNull(snap(dur = -1).toTickReport().durationS)
        assertNull(snap(live = true).toTickReport().durationS)
        assertEquals(60.0, snap().toTickReport().durationS)
    }

    @Test fun positionIsClampedAndInSeconds() {
        assertEquals(5.0, snap().toTickReport().positionS)
        assertEquals(0.0, snap(pos = -4_000).toTickReport().positionS)
        assertEquals(5.0, snap().toTickReport().probe?.timePos)
    }

    @Test fun probeOmitsUnknownValues() {
        val p = snap().toTickReport().probe!!
        assertNull(p.width); assertNull(p.height); assertNull(p.fps); assertNull(p.channels); assertNull(p.videoCodec)
        val full = EngineSnapshot(Phase.READY, false, 0, null, true, videoCodec = "h264", width = 1280, height = 720, fps = 25.0, channels = 6, bufferedMs = 2500).toTickReport().probe!!
        assertEquals(1280L, full.width); assertEquals(720L, full.height); assertEquals(25.0, full.fps); assertEquals(6L, full.channels)
        assertEquals(2.5, full.bufferS); assertTrue(full.tracks.isEmpty())
    }
}
