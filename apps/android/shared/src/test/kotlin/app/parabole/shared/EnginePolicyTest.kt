package app.parabole.shared

import app.parabole.shared.PlayerEngineId.AUTO
import app.parabole.shared.PlayerEngineId.EXOPLAYER
import app.parabole.shared.PlayerEngineId.EXOPLAYER_FFMPEG
import app.parabole.shared.PlayerEngineId.MPV
import app.parabole.shared.PlayerEngineId.VLC
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class EnginePolicyTest {
    private val all = setOf(EXOPLAYER, EXOPLAYER_FFMPEG, MPV, VLC)

    @Test fun autoStartsWithFfmpegExoWhenPresentThenMpvThenVlc() {
        assertEquals(listOf(EXOPLAYER_FFMPEG, MPV, VLC), EnginePolicy.autoChain(all))
        assertEquals(listOf(EXOPLAYER, MPV, VLC), EnginePolicy.autoChain(all - EXOPLAYER_FFMPEG))
        assertEquals(listOf(EXOPLAYER), EnginePolicy.autoChain(setOf(EXOPLAYER)))
    }

    @Test fun pinnedEngineIsUsedAndUnavailableOnesFallBackToAuto() {
        assertEquals(MPV, EnginePolicy.start(MPV, all, null))
        assertEquals(EXOPLAYER_FFMPEG, EnginePolicy.start(AUTO, all, null))
        assertEquals(EXOPLAYER, EnginePolicy.start(VLC, setOf(EXOPLAYER), null))
        assertEquals(EXOPLAYER, EnginePolicy.start(EXOPLAYER_FFMPEG, setOf(EXOPLAYER), null))
    }

    @Test fun rememberedEngineOnlyCountsInAutoAndWhenAvailable() {
        assertEquals(MPV, EnginePolicy.start(AUTO, all, MPV))
        assertEquals(VLC, EnginePolicy.start(VLC, all, MPV))
        assertEquals(EXOPLAYER, EnginePolicy.start(AUTO, setOf(EXOPLAYER), MPV))
    }

    @Test fun autoFallsBackOnFormatFailureOnlyAndOnlyOnce() {
        assertEquals(MPV, EnginePolicy.fallback(AUTO, all, EXOPLAYER_FFMPEG, FailureKind.FORMAT, false))
        assertEquals(VLC, EnginePolicy.fallback(AUTO, all - MPV, EXOPLAYER_FFMPEG, FailureKind.FORMAT, false))
        assertNull(EnginePolicy.fallback(AUTO, all, EXOPLAYER_FFMPEG, FailureKind.FORMAT, true))
        assertNull(EnginePolicy.fallback(AUTO, all, EXOPLAYER_FFMPEG, FailureKind.NETWORK, false))
        assertNull(EnginePolicy.fallback(AUTO, all, EXOPLAYER_FFMPEG, FailureKind.OTHER, false))
        assertNull(EnginePolicy.fallback(AUTO, setOf(EXOPLAYER), EXOPLAYER, FailureKind.FORMAT, false))
        assertNull(EnginePolicy.fallback(AUTO, all, VLC, FailureKind.FORMAT, false))
    }

    @Test fun pinnedEngineNeverFallsBackSilently() {
        for (pinned in listOf(EXOPLAYER, EXOPLAYER_FFMPEG, MPV, VLC)) {
            assertNull(EnginePolicy.fallback(pinned, all, pinned, FailureKind.FORMAT, false))
        }
    }

    @Test fun cycleVisitsEveryAvailableEngineAndWraps() {
        val seen = generateSequence(EXOPLAYER) { EnginePolicy.cycle(all, it) }.take(5).toList()
        assertEquals(listOf(EXOPLAYER, EXOPLAYER_FFMPEG, MPV, VLC, EXOPLAYER), seen)
        assertEquals(EXOPLAYER, EnginePolicy.cycle(setOf(EXOPLAYER), EXOPLAYER))
    }

    @Test fun memoryIsPerHostAndIgnoresCredentialsPortAndCase() {
        val m = EngineMemory()
        m.put("http://user:pw@Host.Example:8080/live/a/b/1.ts", MPV)
        assertEquals(MPV, m.get("https://host.example/other/path?x=1"))
        assertNull(m.get("http://other.example/live/1.ts"))
    }

    @Test fun hostKeyHidesTheHostAndChannelKeyIgnoresQueryOnly() {
        val k = hostKey("http://secret-host.example/live/u/p/1.ts")
        assertTrue("secret" !in k && k.length == 16)
        assertEquals(channelKey("http://h.example/a.ts?token=1"), channelKey("http://h.example/a.ts?token=2"))
        assertNotEquals(channelKey("http://h.example/a.ts"), channelKey("http://h.example/b.ts"))
        assertEquals(hostKey("http://h.example/a"), hostKey("http://h.example/b"))
    }

    @Test fun errorNamesClassify() {
        assertEquals(FailureKind.FORMAT, classifyErrorName("ERROR_CODE_DECODING_FAILED"))
        assertEquals(FailureKind.FORMAT, classifyErrorName("ERROR_CODE_DECODER_INIT_FAILED"))
        assertEquals(FailureKind.FORMAT, classifyErrorName("ERROR_CODE_PARSING_CONTAINER_UNSUPPORTED"))
        assertEquals(FailureKind.NETWORK, classifyErrorName("ERROR_CODE_IO_NETWORK_CONNECTION_FAILED"))
        assertEquals(FailureKind.NETWORK, classifyErrorName("ERROR_CODE_IO_LOADING_FAILED"))
        assertEquals(FailureKind.OTHER, classifyErrorName("ERROR_CODE_VLC_PLAYBACK"))
        assertEquals(FailureKind.OTHER, classifyErrorName(null))
    }

    @Test fun storedEngineRoundTripsAndStaleValuesFallBackToAuto() {
        val store = InMemorySettings()
        val s = AppSettings(store)
        assertEquals(AUTO, s.playerEngine.value)
        s.setPlayerEngine(MPV)
        assertEquals(MPV, AppSettings(store).playerEngine.value)
        store.putString("player_engine", "removed_engine_v0")
        assertEquals(AUTO, AppSettings(store).playerEngine.value)
        store.putString("player_engine", "")
        assertEquals(AUTO, AppSettings(store).playerEngine.value)
        assertEquals(VLC, PlayerEngineId.fromName("vlc"))
        assertEquals(AUTO, PlayerEngineId.fromName(null))
    }
}
