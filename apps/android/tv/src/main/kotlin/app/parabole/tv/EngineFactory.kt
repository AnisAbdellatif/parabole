package app.parabole.tv

import android.content.Context
import android.os.Build
import app.parabole.player.exo.ExoEngine
import app.parabole.shared.EngineSource
import app.parabole.shared.PLog
import app.parabole.shared.PlayerEngine
import app.parabole.shared.PlayerEngineId
import app.parabole.tv.debug.DebugConfig

/**
 * Which engines this build and device can run, and how to build them. mpv and VLC are looked up by name, so a build
 * without their modules (`-PengineMpv=false`, `-PengineVlc=false`) still compiles and simply never lists them.
 */
class EngineFactory(private val context: Context) : EngineSource {
    override val available: Set<PlayerEngineId> by lazy {
        buildSet {
            add(PlayerEngineId.EXOPLAYER)
            if (BuildConfig.ENGINE_FFMPEG && ExoEngine.ffmpegAvailable()) add(PlayerEngineId.EXOPLAYER_FFMPEG)
            if (BuildConfig.ENGINE_MPV && Build.VERSION.SDK_INT >= 26 && abiSupported() && present(MPV_PROVIDER)) add(PlayerEngineId.MPV)
            if (BuildConfig.ENGINE_VLC && abiSupported() && present(VLC_PROVIDER)) add(PlayerEngineId.VLC)
        }
    }

    override fun create(id: PlayerEngineId): PlayerEngine? = when (id) {
        PlayerEngineId.EXOPLAYER, PlayerEngineId.EXOPLAYER_FFMPEG -> ExoEngine(context, id, DebugConfig.SOFTWARE_DECODERS, DebugConfig.forceExoFail)
        PlayerEngineId.MPV -> load(id, MPV_PROVIDER)
        PlayerEngineId.VLC -> load(id, VLC_PROVIDER)
        PlayerEngineId.AUTO -> null
    }

    private fun load(id: PlayerEngineId, provider: String): PlayerEngine? = try {
        Class.forName(provider).getMethod("create", Context::class.java).invoke(null, context) as PlayerEngine
    } catch (t: Throwable) {
        PLog.i("engine ${id.name} failed to load: ${(t.cause ?: t)::class.java.simpleName}")
        null
    }

    private fun present(provider: String) = runCatching { Class.forName(provider) }.isSuccess

    private fun abiSupported() = Build.SUPPORTED_ABIS.any { it in NATIVE_ABIS }

    private companion object {
        const val MPV_PROVIDER = "app.parabole.player.mpv.MpvProvider"
        const val VLC_PROVIDER = "app.parabole.player.vlc.VlcProvider"
        val NATIVE_ABIS = setOf("arm64-v8a", "armeabi-v7a", "x86_64")
    }
}
