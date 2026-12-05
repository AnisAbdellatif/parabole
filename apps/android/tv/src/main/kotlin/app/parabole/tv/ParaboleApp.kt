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
import app.parabole.shared.PlayerController
import app.parabole.shared.SourcesViewModel
import app.parabole.tv.debug.DebugConfig
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull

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
    private var resumed = false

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
        val controller = player ?: PlayerController(app, repo, scope, live::neighbor, DebugConfig.SOFTWARE_DECODERS).also { player = it; trackLastChannel(it) }
        controller.start(streamId)
    }

    private fun trackLastChannel(controller: PlayerController) = scope.launch {
        controller.driver.ui.map { it.streamId.takeIf { _ -> it.isLive } }.distinctUntilChanged().collect { id -> if (id != null) settings.lastChannel = id }
    }

    /** Cold start with "resume last channel" on: tunes straight into the last live channel. */
    fun resumeLastChannelOnce() {
        if (resumed) return
        resumed = true
        val last = settings.lastChannel ?: return
        if (settings.resumeLast.value && player == null) play(last)
    }

    fun closePlayer() {
        val controller = player ?: return
        player = null
        scope.launch { controller.release() }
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
        player?.let { withTimeoutOrNull(2_000) { it.release() } }
        player = null
        host.close()
    }
}
