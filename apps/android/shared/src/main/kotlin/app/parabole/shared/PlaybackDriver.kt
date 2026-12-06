package app.parabole.shared

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import uniffi.parabole_ffi.CoreEvent
import uniffi.parabole_ffi.Directive
import uniffi.parabole_ffi.PlayRequestItem
import uniffi.parabole_ffi.PlaySession
import uniffi.parabole_ffi.TickReport
import uniffi.parabole_ffi.TrackItem
import uniffi.parabole_ffi.TrackKindItem

/** What the driver needs from the player; [PlayerController] implements it on the main thread over the active engine. */
interface PlayerPort {
    fun open(request: PlayRequestItem)
    fun selectTrack(kind: TrackKindItem, id: Long?)
    /** Null while the player is not ready to be reported on. */
    fun report(): TickReport?
}

enum class PlayStatus { REQUESTING, ACTIVE, ENDED, FAILED }

data class AutoNextState(val seconds: Int, val title: String)

/** Playback clock; its own flow so the 1 s tick does not recompose anything that only reads [PlayerUiState]. */
data class Progress(val positionS: Double = 0.0, val durationS: Double? = null)

data class PlayerUiState(
    val status: PlayStatus = PlayStatus.REQUESTING,
    val title: String = "",
    val isLive: Boolean = false,
    val streamId: Long? = null,
    val tracks: List<TrackItem> = emptyList(),
    val autoNext: AutoNextState? = null,
    val zapDigits: String? = null,
    val zapTitle: String? = null,
    val gaveUp: String? = null,
    val error: String? = null,
)

/**
 * Session/tick logic without ExoPlayer: owns the open [PlaySession], runs the tick loop, applies
 * the directives and drives channel stepping and numeric zapping. Call from the player's thread (main on Android).
 */
class PlaybackDriver(
    private val repo: CoreRepository,
    private val port: PlayerPort,
    scope: CoroutineScope,
    private val neighbor: suspend (current: Long, delta: Int) -> Long? = { _, _ -> null },
    private val tickMs: Long = 1000,
    private val zapPollMs: Long = 500,
) {
    private val mutable = MutableStateFlow(PlayerUiState())
    val ui: StateFlow<PlayerUiState> = mutable.asStateFlow()
    private val progressFlow = MutableStateFlow(Progress())
    val progress: StateFlow<Progress> = progressFlow.asStateFlow()
    private val toastFlow = MutableSharedFlow<String>(extraBufferCapacity = 8)
    val toasts: SharedFlow<String> = toastFlow.asSharedFlow()
    private val screenOn = MutableStateFlow(false)
    val keepScreenOn: StateFlow<Boolean> = screenOn.asStateFlow()

    private val lifetime = SupervisorJob(scope.coroutineContext[Job])
    private val scope = CoroutineScope(scope.coroutineContext + lifetime)
    private val tickLock = Mutex()
    @Volatile
    private var session: PlaySession? = null
    private var tickJob: Job? = null
    private var zapJob: Job? = null
    private var autoNextJob: Job? = null

    init {
        this.scope.launch(start = CoroutineStart.UNDISPATCHED) { repo.events.collect { onEvent(it) } }
    }

    fun toast(text: String) {
        toastFlow.tryEmit(text)
    }

    /** Asks the core to resolve [streamId]; the session arrives as `PlayReady`. */
    fun start(streamId: Long) {
        if (!lifetime.isActive) return
        mutable.update { it.copy(status = PlayStatus.REQUESTING, error = null, gaveUp = null) }
        scope.launch { request { repo.play(streamId) } }
    }

    private suspend fun onEvent(event: CoreEvent) {
        when (event) {
            is CoreEvent.PlayReady -> attach(event.session)
            is CoreEvent.PlayFailed -> fail(event.detail)
            is CoreEvent.Toast -> toastFlow.tryEmit(event.text)
            is CoreEvent.Error -> if (mutable.value.status == PlayStatus.REQUESTING || session != null) fail(event.detail)
            else -> Unit
        }
    }

    private fun fail(detail: String) {
        // zapping to a bad channel keeps the current one playing
        val text = friendlyError(detail)
        if (session != null) toastFlow.tryEmit(text) else mutable.update { it.copy(status = PlayStatus.FAILED, error = text) }
    }

    private suspend fun attach(next: PlaySession) {
        tickJob?.cancel()
        autoNextJob?.cancel()
        session?.let { repo.call { _ -> it.shutdown() } }
        session = next
        val req = repo.call { next.request() }
        val id = request { repo.call { next.streamId() } }
        progressFlow.value = Progress()
        mutable.update { PlayerUiState(status = PlayStatus.ACTIVE, title = req.title, isLive = req.isLive, streamId = id) }
        port.open(req)
        tickJob = scope.launch { while (isActive) { delay(tickMs); tick() } }
    }

    /** Also call on every player state change so a failure is seen without waiting for the next second. */
    fun tickNow() {
        scope.launch { tick() }
    }

    private suspend fun tick() = tickLock.withLock {
        val s = session ?: return@withLock
        val report = port.report() ?: return@withLock
        val directives = request { repo.call { s.tick(report) } } ?: return@withLock
        progressFlow.update { Progress(report.positionS ?: it.positionS, report.durationS) }
        mutable.update { it.copy(tracks = report.probe?.tracks ?: it.tracks) }
        directives.forEach { apply(it) }
    }

    private fun apply(d: Directive) {
        when (d) {
            is Directive.Reopen -> reopen(d.request)
            is Directive.SwitchTo -> reopen(d.request)
            is Directive.SelectTrack -> port.selectTrack(d.kind, d.id)
            is Directive.Toast -> toastFlow.tryEmit(d.text)
            is Directive.KeepScreenOn -> screenOn.value = d.on
            is Directive.AutoNext -> startAutoNext(d.seconds.toInt(), d.title)
            is Directive.GaveUp -> mutable.update { it.copy(gaveUp = friendlyError(d.detail)) }
            is Directive.Stop -> mutable.update { it.copy(status = PlayStatus.ENDED) }
        }
    }

    private fun reopen(request: PlayRequestItem) {
        mutable.update { it.copy(title = request.title, isLive = request.isLive, gaveUp = null) }
        port.open(request)
    }

    /** After `GaveUp` on a live stream: a fresh retry budget. */
    fun retry() {
        val s = session ?: return
        scope.launch { request { repo.call { s.retry() } }?.let { reopen(it) } }
    }

    private fun startAutoNext(seconds: Int, title: String) {
        if (autoNextJob?.isActive == true) return
        autoNextJob = scope.launch {
            for (left in seconds downTo 1) {
                mutable.update { it.copy(autoNext = AutoNextState(left, title)) }
                delay(1000)
            }
            confirmAutoNext(true)
        }
    }

    fun confirmAutoNext(playNow: Boolean) {
        val s = session ?: return
        autoNextJob?.cancel()
        mutable.update { it.copy(autoNext = null) }
        scope.launch {
            val next = request { repo.call { s.autonextConfirm(playNow) } }
            if (next != true) mutable.update { it.copy(status = PlayStatus.ENDED) }
        }
    }

    /** Next/previous channel: the list the user sees first, the core's list as fallback. */
    fun channelStep(delta: Int) {
        val s = session ?: return
        scope.launch {
            val current = request { repo.call { s.streamId() } } ?: return@launch
            val target = neighbor(current, delta) ?: request { repo.call { s.channelStep(delta) } }
            if (target != null && target != current) request { repo.play(target) }
        }
    }

    fun zapDigit(digit: Int) {
        val s = session ?: return
        scope.launch {
            val view = request { repo.call { s.zapDigit(digit.toUByte()) } } ?: return@launch
            mutable.update { it.copy(zapDigits = view.digits, zapTitle = view.title) }
            if (zapJob?.isActive != true) zapJob = scope.launch { pollZap(s) }
        }
    }

    private suspend fun pollZap(s: PlaySession) {
        while (true) {
            delay(zapPollMs)
            val target = request { repo.call { s.zapPoll() } }
            val pending = request { repo.call { s.zapPending() } }
            if (target != null) request { repo.play(target) }
            if (pending == null) break
            mutable.update { it.copy(zapDigits = pending.digits, zapTitle = pending.title) }
        }
        mutable.update { it.copy(zapDigits = null, zapTitle = null) }
    }

    /** OK while digits are pending: jump to the typed channel now. */
    fun zapCommit() {
        val s = session ?: return
        scope.launch {
            val target = request { repo.call { s.zapCommit() } }
            mutable.update { it.copy(zapDigits = null, zapTitle = null) }
            if (target != null) request { repo.play(target) }
        }
    }

    fun zapCancel() {
        val s = session ?: return
        scope.launch { request { repo.call { s.zapCancel() } } }
        mutable.update { it.copy(zapDigits = null, zapTitle = null) }
    }

    /** Closes the session first (final position save). Idempotent. */
    suspend fun release() {
        lifetime.cancel()
        session?.let { s ->
            // Keep the handle until shutdown finishes so activity teardown can finish a pending close.
            runCatching { withContext(NonCancellable) { withContext(Dispatchers.IO) { s.shutdown() } } }
            session = null
        }
        mutable.update { it.copy(status = PlayStatus.ENDED) }
    }

    private suspend fun <T> request(block: suspend () -> T): T? = try {
        block()
    } catch (e: CoreFailure) {
        mutable.update { it.copy(error = friendlyError(e.text)) }
        null
    }
}
