package app.parabole.tv.debug

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import app.parabole.shared.PlayerEngineId
import app.parabole.tv.ParaboleApp

/**
 * `am broadcast -a app.parabole.tv.DEBUG_SET_ENGINE -p app.parabole.tv --es engine EXOPLAYER|EXOPLAYER_FFMPEG|MPV|VLC|AUTO`
 * `am broadcast -a app.parabole.tv.DEBUG_FORCE_EXO_FAIL -p app.parabole.tv --ez on true|false`
 */
class DebugEngineReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val app = context.applicationContext as ParaboleApp
        when (intent.action) {
            "app.parabole.tv.DEBUG_SET_ENGINE" -> app.container.settings.setPlayerEngine(PlayerEngineId.fromName(intent.getStringExtra("engine")))
            "app.parabole.tv.DEBUG_FORCE_EXO_FAIL" -> DebugConfig.forceExoFail = intent.getBooleanExtra("on", true)
        }
    }
}
