package app.parabole.tv

import android.app.Application
import android.content.pm.ApplicationInfo
import android.util.Log
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import app.parabole.bridge.CoreHost
import app.parabole.shared.AppSettings
import app.parabole.shared.CoreFailure
import app.parabole.shared.CoreRepository
import app.parabole.shared.Destination
import app.parabole.shared.GuideViewModel
import app.parabole.shared.HomeViewModel
import app.parabole.shared.SearchViewModel
import app.parabole.shared.LiveViewModel
import app.parabole.shared.PLog
import app.parabole.shared.EngineMemory
import app.parabole.shared.EnginePolicy
import app.parabole.shared.PlayerController
import app.parabole.shared.PlayerEngineId
import app.parabole.shared.SourcesViewModel
import app.parabole.tv.ui.player.engineLabel
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch

class ParaboleApp : Application() {
    val container: AppContainer by lazy { AppContainer(this) }

    override fun onCreate() {
        super.onCreate()
        if (applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE != 0) PLog.sink = { Log.i("PARABOLE", it) }
    }
}

/** Process-wide state: survives activity recreation. */
class AppContainer(private val app: Application) {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private val host = CoreHost(app)
    val repo = CoreRepository({ host.core() }, host.events)
    val sources = SourcesViewModel(repo, scope)
    val live = LiveViewModel(repo, scope)
    val home = HomeViewModel(repo, scope)
    val guide = GuideViewModel(repo, scope)
    val search = SearchViewModel(repo, scope)
    val settings = AppSettings(SharedPrefsSettings(app))
    val engines = EngineFactory(app)
    private val engineMemory = EngineMemory()
    private val activeFlow = MutableStateFlow(EnginePolicy.start(settings.playerEngine.value, engines.available, null))

    /** Engine of the current stream; before any playback, the one the next stream would start with. */
    val activeEngine: StateFlow<PlayerEngineId> = activeFlow.asStateFlow()
    private var resumed = false
    private var playerJob: Job? = null
    private val closingPlayers = mutableSetOf<PlayerController>()

    /** Current root destination; null until the first sources load picks the start one. */
    var destination: Destination? by mutableStateOf(null)

    /** Non-null while the player screen is up. */
    var player: PlayerController? by mutableStateOf(null)
        private set

    /** Last stream asked for; lets the player's Retry start over after a failed open. */
    var lastPlayId: Long? = null
        private set

    fun play(streamId: Long) {
        lastPlayId = streamId
        val controller = player ?: newController().also { player = it }
        controller.start(streamId)
    }

    private fun newController(): PlayerController {
        val job = SupervisorJob(scope.coroutineContext[Job]).also { playerJob = it }
        val playback = CoroutineScope(scope.coroutineContext + job)
        val controller = PlayerController(repo, playback, engines, settings, engineMemory, live::neighbor) {
            app.getString(R.string.engine_switched, app.getString(engineLabel(it)))
        }
        playback.launch {
            controller.engine.filterNotNull().collect { activeFlow.value = it.id }
        }
        playback.launch {
            controller.driver.ui.map { it.streamId.takeIf { _ -> it.isLive } }.distinctUntilChanged().collect { id -> if (id != null) settings.lastChannel = id }
        }
        return controller
    }

    init {
        scope.launch {
            settings.playerEngine.collect { if (player == null) activeFlow.value = EnginePolicy.start(it, engines.available, null) }
        }
    }

    /** Cold start with "resume last channel" on: tunes straight into the last live channel. */
    fun resumeLastChannelOnce() {
        if (resumed) return
        resumed = true
        val last = settings.lastChannel ?: return
        if (settings.resumeLast.value && player == null) play(last)
    }

    fun closePlayer() {
        val controller = detachPlayer() ?: return
        scope.launch { releasePlayer(controller) }
    }

    private fun detachPlayer(): PlayerController? {
        val controller = player ?: return null
        playerJob?.cancel()
        playerJob = null
        closingPlayers += controller
        player = null
        return controller
    }

    private suspend fun releasePlayer(controller: PlayerController) {
        try {
            controller.release()
        } finally {
            closingPlayers -= controller
        }
    }

    fun onBackground() = quietly { it.onBackground() }
    fun onForeground() = quietly { it.onForeground() }

    private fun quietly(block: (uniffi.parabole_ffi.ParaboleCore) -> Unit) {
        scope.launch {
            try {
                repo.call(block)
            } catch (_: CoreFailure) {
            }
        }
    }

    /** Sessions first (final position save), then the core. Blocks the caller briefly. */
    suspend fun shutdown() {
        detachPlayer()
        // A close may still be waiting to resume on Main, which the activity is blocking here.
        closingPlayers.toList().forEach { releasePlayer(it) }
        host.close()
    }
}
