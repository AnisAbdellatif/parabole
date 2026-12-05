package app.parabole.tv.debug

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import app.parabole.tv.ParaboleApp

/** `adb shell am broadcast -a app.parabole.tv.DEBUG_ADD_SOURCE -n app.parabole.tv/.debug.DebugAddSourceReceiver --es url <playlist> [--es name <name>]` */
class DebugAddSourceReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val url = intent.getStringExtra("url") ?: return
        val app = context.applicationContext as ParaboleApp
        app.container.sources.add(url, intent.getStringExtra("name").orEmpty())
    }
}
