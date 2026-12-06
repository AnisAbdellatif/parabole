package app.parabole.shared

import android.content.Context
import android.view.View
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.parabole_ffi.MediaKind
import uniffi.parabole_ffi.PlayRequestItem
import uniffi.parabole_ffi.PlayerState
import uniffi.parabole_ffi.TickReport
import uniffi.parabole_ffi.TrackKindItem

/** Opens record titles only: request URLs carry credentials. */
private class FakeEngine(override val id: PlayerEngineId, val log: MutableList<String>) : PlayerEngine {
    override val caps = EngineCaps(true, true, false)
    override val buffering: StateFlow<Boolean> = MutableStateFlow(false)
    override val quality: StateFlow<String?> = MutableStateFlow(null)
    override var failureKind: FailureKind? = null
    override var audioUnsupported = false
    override val audioCodec: String? = null
    override var onChange: (() -> Unit)? = null
    var state: PlayerState = PlayerState.Loading
    var released = false
    var startS: Double? = null
    override fun open(request: PlayRequestItem) { log.add("open ${id.name} ${request.title}"); startS = request.startS }
    override fun selectTrack(kind: TrackKindItem, id: Long?) = Unit
    override fun report(): TickReport = TickReport(42.0, null, state, null)
    override fun createVideoView(context: Context): View = error("not used")
    override fun play() = Unit
    override fun pause() = Unit
    override fun isPaused() = false
    override fun seekTo(positionMs: Long) = Unit
    override fun positionMs() = 42_000L
    override fun durationMs(): Long? = null
    override fun setSpeed(value: Float) = Unit
    override fun release() { released = true }
}

private class FakeSource(override val available: Set<PlayerEngineId>, val log: MutableList<String>) : EngineSource {
    val made = HashMap<PlayerEngineId, FakeEngine>()
    override fun create(id: PlayerEngineId): PlayerEngine? = FakeEngine(id, log).also { made[id] = it }
}

class PlayerControllerTest {
    private val all = setOf(PlayerEngineId.EXOPLAYER, PlayerEngineId.MPV, PlayerEngineId.VLC)
    private fun req(path: String, live: Boolean = true) =
        PlayRequestItem("http://secret.example/$path", emptyList(), null, null, MediaKind.LIVE, path, live)

    private fun failFormat(e: FakeEngine) { e.state = PlayerState.Failed("ERROR_CODE_DECODING_FAILED"); e.failureKind = FailureKind.FORMAT }

    private fun withController(setting: PlayerEngineId, block: (PlayerController, FakeSource, List<String>, EngineMemory) -> Unit) {
        TestCore().use { t ->
            val log = java.util.concurrent.CopyOnWriteArrayList<String>()
            val source = FakeSource(all, log)
            val store = InMemorySettings()
            val settings = AppSettings(store).also { it.setPlayerEngine(setting) }
            val memory = EngineMemory()
            val c = PlayerController(t.repo, t.mainScope, source, settings, memory, switchedText = { "Switched to ${it.key}" })
            block(c, source, log, memory)
        }
    }

    @Test fun autoSwitchesOnceOnFormatFailureAndRemembersTheWorkingEngine() = withController(PlayerEngineId.AUTO) { c, src, log, memory ->
        c.open(req("a.ts"))
        val exo = src.made.getValue(PlayerEngineId.EXOPLAYER)
        failFormat(exo)
        assertEquals(PlayerState.Loading, c.report()?.state)
        assertTrue(exo.released)
        assertEquals(PlayerEngineId.MPV, c.engine.value?.id)
        assertEquals(listOf("open EXOPLAYER a.ts", "open MPV a.ts"), log.toList())
        val mpv = src.made.getValue(PlayerEngineId.MPV)
        mpv.state = PlayerState.Playing
        assertEquals(PlayerState.Playing, c.report()?.state)
        assertEquals(PlayerEngineId.MPV, memory.get("http://secret.example/zzz"))
        failFormat(mpv)
        assertTrue(c.report()?.state is PlayerState.Failed)
        assertEquals(PlayerEngineId.MPV, c.engine.value?.id)
    }

    @Test fun vodResumesAtTheSamePositionAfterTheSwitch() = withController(PlayerEngineId.AUTO) { c, src, _, _ ->
        c.open(req("m.mkv", live = false))
        failFormat(src.made.getValue(PlayerEngineId.EXOPLAYER))
        c.report()
        assertEquals(42.0, src.made.getValue(PlayerEngineId.MPV).startS)
    }

    @Test fun nextChannelOnTheSameHostStartsOnTheRememberedEngine() = withController(PlayerEngineId.AUTO) { c, src, log, _ ->
        c.open(req("a.ts"))
        failFormat(src.made.getValue(PlayerEngineId.EXOPLAYER))
        c.report()
        src.made.getValue(PlayerEngineId.MPV).state = PlayerState.Playing
        c.report()
        c.open(req("b.ts"))
        assertEquals("open MPV b.ts", log.last())
    }

    @Test fun pinnedEngineReportsTheFailureInsteadOfSwitching() = withController(PlayerEngineId.EXOPLAYER) { c, src, log, _ ->
        c.open(req("a.ts"))
        failFormat(src.made.getValue(PlayerEngineId.EXOPLAYER))
        assertTrue(c.report()?.state is PlayerState.Failed)
        assertEquals(listOf("open EXOPLAYER a.ts"), log.toList())
    }

    @Test fun networkFailuresDoNotSwitchEngines() = withController(PlayerEngineId.AUTO) { c, src, log, _ ->
        c.open(req("a.ts"))
        val exo = src.made.getValue(PlayerEngineId.EXOPLAYER)
        exo.state = PlayerState.Failed("ERROR_CODE_IO_NETWORK_CONNECTION_FAILED")
        exo.failureKind = FailureKind.NETWORK
        assertTrue(c.report()?.state is PlayerState.Failed)
        assertEquals(1, log.size)
    }

    @Test fun silentAudioCountsAsAFormatFailureInAuto() = withController(PlayerEngineId.AUTO) { c, src, _, _ ->
        c.open(req("a.ts"))
        val exo = src.made.getValue(PlayerEngineId.EXOPLAYER)
        exo.state = PlayerState.Playing
        exo.audioUnsupported = true
        c.report()
        assertEquals(PlayerEngineId.MPV, c.engine.value?.id)
    }

    @Test fun manualSwitchPinsTheStreamAndAZapGoesBackToPolicy() = withController(PlayerEngineId.AUTO) { c, _, log, _ ->
        c.open(req("a.ts"))
        assertEquals(PlayerEngineId.MPV, c.switchEngine())
        assertEquals("open MPV a.ts", log.last())
        c.open(req("a.ts"))
        assertEquals("open MPV a.ts", log.last())
        c.open(req("b.ts"))
        assertEquals("open EXOPLAYER b.ts", log.last())
    }

    @Test fun cancelledReleaseFreesTheEngineAndPreventsReopen() = withController(PlayerEngineId.AUTO) { c, src, log, _ ->
        c.open(req("a.ts"))
        val engine = src.made.getValue(PlayerEngineId.EXOPLAYER)
        runBlocking {
            launch {
                coroutineContext.cancel()
                c.release()
            }.join()
        }
        assertTrue(engine.released)
        assertEquals(null, engine.onChange)
        assertEquals(null, c.engine.value)
        c.switchEngine()
        c.open(req("b.ts"))
        assertEquals(listOf("open EXOPLAYER a.ts"), log.toList())
    }

    @Test fun nonNetworkUrlsAreNeverHandedToAnEngine() = withController(PlayerEngineId.AUTO) { c, _, log, _ ->
        c.open(PlayRequestItem("file:///data/x", emptyList(), null, null, MediaKind.LIVE, "bad", true))
        assertTrue(c.report()?.state is PlayerState.Failed)
        assertFalse(log.any { it.contains("bad") })
    }
}
