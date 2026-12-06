package app.parabole.tv.debug

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import app.parabole.shared.PlayerEngineId
import app.parabole.shared.PLog
import app.parabole.tv.ParaboleApp
import uniffi.parabole_ffi.TrackKindItem

/**
 * `am broadcast -a app.parabole.tv.DEBUG_SET_ENGINE -p app.parabole.tv --es engine EXOPLAYER|EXOPLAYER_FFMPEG|MPV|VLC|AUTO`
 * `am broadcast -a app.parabole.tv.DEBUG_PLAY -p app.parabole.tv --el id <stream id>` (ids follow playlist order in a fresh install)
 * `am broadcast -a app.parabole.tv.DEBUG_STATUS -p app.parabole.tv` logs engine, state, position, audio codec and track count (no URLs)
 * * `am broadcast -a app.parabole.tv.DEBUG_AUDIO -p app.parabole.tv --ei n <0-based audio track>`
 * `am broadcast -a app.parabole.tv.DEBUG_SWITCH -p app.parabole.tv` cycles the current stream to the next engine (like the Player button)
 * `am broadcast -a app.parabole.tv.DEBUG_FORCE_EXO_FAIL -p app.parabole.tv --ez on true|false`
 */
class DebugEngineReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val app = context.applicationContext as ParaboleApp
        when (intent.action) {
            "app.parabole.tv.DEBUG_SET_ENGINE" -> app.container.settings.setPlayerEngine(PlayerEngineId.fromName(intent.getStringExtra("engine")))
            "app.parabole.tv.DEBUG_PLAY" -> app.container.play(intent.getLongExtra("id", 0))
            "app.parabole.tv.DEBUG_STATUS" -> {
                val c = app.container.player
                val e = c?.engine?.value
                val r = c?.report()
                PLog.i("STATUS engine=${e?.id} state=${r?.state} pos=${r?.positionS} dur=${r?.durationS} audio=${e?.audioCodec} size=${r?.probe?.width}x${r?.probe?.height} ch=${r?.probe?.channels} tracks=${r?.probe?.tracks?.joinToString(",") { "${it.kind.name.take(1)}${it.id}:${it.lang}:${if (it.selected) "sel" else "-"}" }}")
            }
            "app.parabole.tv.DEBUG_AUDIO" -> app.container.player?.let { c ->
                val audio = c.report()?.probe?.tracks?.filter { it.kind == TrackKindItem.AUDIO }.orEmpty()
                audio.getOrNull(intent.getIntExtra("n", 0))?.let { c.selectTrack(TrackKindItem.AUDIO, it.id) }
            }
            "app.parabole.tv.DEBUG_SWITCH" -> app.container.player?.switchEngine()
            "app.parabole.tv.DEBUG_FORCE_EXO_FAIL" -> DebugConfig.forceExoFail = intent.getBooleanExtra("on", true)
        }
    }
}
