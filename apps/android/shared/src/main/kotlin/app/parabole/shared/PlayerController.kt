package app.parabole.shared

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import uniffi.parabole_ffi.PlayRequestItem
import uniffi.parabole_ffi.PlayerState
import uniffi.parabole_ffi.TickReport
import uniffi.parabole_ffi.TrackKindItem

/**
 * Engine-agnostic player owner: picks the engine with [EnginePolicy], falls back once per channel in AUTO,
 * and gives the driver one [PlayerPort]. Main thread only. Request URLs carry credentials: never log them.
 */
class PlayerController(
    repo: CoreRepository,
    private val scope: CoroutineScope,
    private val engines: EngineSource,
    private val settings: AppSettings,
    private val memory: EngineMemory,
    neighbor: suspend (current: Long, delta: Int) -> Long? = { _, _ -> null },
    private val switchedText: (PlayerEngineId) -> String = { "Switched to ${it.key}" },
) : PlayerPort {
    private val engineFlow = MutableStateFlow<PlayerEngine?>(null)
    val engine: StateFlow<PlayerEngine?> = engineFlow.asStateFlow()
    private val bufferingFlow = MutableStateFlow(false)
    private val qualityFlow = MutableStateFlow<String?>(null)
    private val speedFlow = MutableStateFlow(1f)
    val buffering: StateFlow<Boolean> = bufferingFlow.asStateFlow()
    val quality: StateFlow<String?> = qualityFlow.asStateFlow()
    val speed: StateFlow<Float> = speedFlow.asStateFlow()

    private val broken = HashSet<PlayerEngineId>()
    private var bridge: Job? = null
    private var lastRequest: PlayRequestItem? = null
    private var channel: String? = null
    private var switched = false
    private var pinned: PlayerEngineId? = null
    private var remember: PlayerEngineId? = null
    private var openedAt = 0L
    private var actionAt = 0L
    private var readyLogged = true
    private var lastLog = ""
    private var blocked = false
    private var released = false

    val driver = PlaybackDriver(repo, this, scope, neighbor)

    val availableEngines: Set<PlayerEngineId> get() = engines.available - broken

    /** Remote key that starts a new stream: the time to first picture is measured from here. */
    fun markUserAction() {
        actionAt = nowMs()
    }

    override fun open(request: PlayRequestItem) {
        if (released) return
        val key = channelKey(request.url)
        if (key != channel) {
            channel = key
            switched = false
            pinned = null
            remember = null
        }
        lastRequest = request
        blocked = !isStreamUrl(request.url)
        if (blocked) return
        val now = nowMs()
        openedAt = if (now - actionAt < 5_000) actionAt else now
        readyLogged = false
        startOn(pinned ?: EnginePolicy.start(settings.playerEngine.value, availableEngines, memory.get(request.url)), request)
    }

    private fun startOn(id: PlayerEngineId, request: PlayRequestItem) {
        var e = engineFlow.value
        if (e == null || e.id != id) e = install(build(id))
        e.open(request)
        if (e.caps.supportsSpeed) e.setSpeed(speedFlow.value)
    }

    private fun build(id: PlayerEngineId): PlayerEngine {
        var want = id
        while (true) {
            engines.create(want)?.let { return it }
            check(want != PlayerEngineId.EXOPLAYER) { "no player engine could be created" }
            broken += want
            want = EnginePolicy.start(settings.playerEngine.value, availableEngines, null)
        }
    }

    private fun install(next: PlayerEngine): PlayerEngine {
        val old = engineFlow.value
        old?.onChange = null
        next.onChange = { driver.tickNow() }
        engineFlow.value = next
        bridge?.cancel()
        bridge = scope.launch {
            launch { next.buffering.collect { bufferingFlow.value = it } }
            launch { next.quality.collect { qualityFlow.value = it } }
        }
        old?.release()
        return next
    }

    override fun selectTrack(kind: TrackKindItem, id: Long?) {
        engineFlow.value?.selectTrack(kind, id)
    }

    override fun report(): TickReport? {
        if (blocked) return TickReport(0.0, null, PlayerState.Failed("ERROR_CODE_IO_BAD_URL_SCHEME"), null)
        val e = engineFlow.value ?: return null
        val r = e.report() ?: return null
        log(e, r)
        val failed = r.state as? PlayerState.Failed
        val failure = when {
            failed != null -> e.failureKind ?: classifyErrorName(failed.detail)
            e.audioUnsupported && r.state == PlayerState.Playing -> FailureKind.FORMAT
            else -> null
        }
        if (failure != null) {
            val next = EnginePolicy.fallback(pinned ?: settings.playerEngine.value, availableEngines, e.id, failure, switched)
            if (next != null && switchForFailure(next, e)) return TickReport(r.positionS, r.durationS, PlayerState.Loading, r.probe)
        } else if (r.state == PlayerState.Playing || r.state == PlayerState.Paused) {
            remember?.takeIf { it == e.id }?.let { id -> lastRequest?.let { memory.put(it.url, id) }; remember = null }
        }
        return r
    }

    private fun switchForFailure(next: PlayerEngineId, from: PlayerEngine): Boolean {
        val req = lastRequest ?: return false
        switched = true
        startOn(next, resumeAt(req, from))
        engineFlow.value?.let { remember = it.id; driver.toast(switchedText(it.id)) }
        return true
    }

    private fun resumeAt(req: PlayRequestItem, from: PlayerEngine?): PlayRequestItem {
        val pos = from?.positionMs()?.takeIf { !req.isLive && it > 0 }
        return if (pos != null) req.copy(startS = pos / 1000.0) else req
    }

    /** Manual "Player" switch for the current stream only: pinned (no silent fallback), reopens at the same position. */
    fun switchEngine(reopen: Boolean = true): PlayerEngineId {
        val next = EnginePolicy.cycle(availableEngines, engineFlow.value?.id ?: PlayerEngineId.EXOPLAYER)
        pinned = next
        if (reopen && !released) {
            lastRequest?.let { startOn(next, resumeAt(it, engineFlow.value)) }
            engineFlow.value?.let { driver.toast(switchedText(it.id)) }
        }
        return next
    }

    private fun log(e: PlayerEngine, r: TickReport) {
        val state = when (r.state) {
            is PlayerState.Failed -> "FAILED"
            PlayerState.Loading -> "BUFFERING"
            PlayerState.Ended -> "ENDED"
            else -> "READY"
        }
        val p = r.probe
        val line = "player engine=${e.id.name} state=$state size=${p?.width ?: 0}x${p?.height ?: 0} audio=${e.audioCodec ?: "none"}"
        if (line == lastLog) return
        lastLog = line
        PLog.i(line)
        if (state == "READY" && !readyLogged) {
            readyLogged = true
            PLog.i("player ready_ms=${nowMs() - openedAt}")
        }
    }

    fun start(streamId: Long) {
        markUserAction()
        driver.start(streamId)
    }

    fun togglePause() {
        val e = engineFlow.value ?: return
        if (e.isPaused()) e.play() else e.pause()
        driver.tickNow()
    }

    fun setSpeed(value: Float) {
        engineFlow.value?.takeIf { it.caps.supportsSpeed }?.setSpeed(value)
        speedFlow.value = value
    }

    fun restart() {
        engineFlow.value?.seekTo(0)
    }

    fun seekBy(deltaMs: Long) {
        val e = engineFlow.value ?: return
        val duration = e.durationMs() ?: return
        e.seekTo((e.positionMs() + deltaMs).coerceIn(0, duration))
    }

    /** Closes the session first (final position save), then frees the engine. */
    suspend fun release() {
        released = true
        bridge?.cancel()
        try {
            driver.release()
        } finally {
            val engine = engineFlow.value
            engineFlow.value = null
            engine?.let { it.onChange = null; it.release() }
        }
    }
}

private fun nowMs() = System.nanoTime() / 1_000_000
