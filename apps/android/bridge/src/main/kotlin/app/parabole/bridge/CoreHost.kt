package app.parabole.bridge

import android.content.Context
import android.os.Build
import android.os.Handler
import android.os.Looper
import kotlinx.coroutines.flow.SharedFlow
import uniffi.parabole_ffi.CoreConfig
import uniffi.parabole_ffi.CoreEvent
import uniffi.parabole_ffi.ParaboleCore
import uniffi.parabole_ffi.Platform
import java.io.File

/** Owns the one [ParaboleCore] of the process. `core()` blocks (database open): call it off the main thread. */
class CoreHost(context: Context) {
    private val appContext = context.applicationContext
    private val bus = EventBus(Handler(Looper.getMainLooper())::post)
    private var core: ParaboleCore? = null

    val events: SharedFlow<CoreEvent> get() = bus.events

    @Synchronized
    fun core(): ParaboleCore = core ?: open().also { core = it }

    /** Close every PlaySession before calling this: it saves the final position. */
    @Synchronized
    fun close() {
        core?.shutdown()
        core = null
    }

    private fun open(): ParaboleCore {
        val data = File(appContext.filesDir, "parabole").apply { mkdirs() }
        val cache = File(appContext.cacheDir, "parabole").apply { mkdirs() }
        val config = CoreConfig(data.absolutePath, cache.absolutePath, platform(), versionName())
        return ParaboleCore.open(config, bus)
    }

    private fun versionName(): String =
        runCatching { appContext.packageManager.getPackageInfo(appContext.packageName, 0).versionName }.getOrNull() ?: "0"

    companion object {
        fun platform(): Platform = if (Build.MANUFACTURER.equals("Amazon", ignoreCase = true)) Platform.FIRE_TV else Platform.ANDROID_TV
    }
}
