package app.parabole.tv.ui.player

import android.view.KeyEvent
import app.parabole.shared.Overlay
import app.parabole.shared.PlayerController

private const val SEEK_MS = 10_000L

/** Remote keys while no overlay holds focus. Returns true when consumed; OK is handled by the caller (long press). */
fun handleRemoteKey(code: Int, c: PlayerController, live: Boolean, open: (Overlay) -> Unit): Boolean {
    val d = c.driver
    val digit = when (code) {
        in KeyEvent.KEYCODE_0..KeyEvent.KEYCODE_9 -> code - KeyEvent.KEYCODE_0
        in KeyEvent.KEYCODE_NUMPAD_0..KeyEvent.KEYCODE_NUMPAD_9 -> code - KeyEvent.KEYCODE_NUMPAD_0
        else -> -1
    }
    return when {
        digit >= 0 -> { c.markUserAction(); d.zapDigit(digit); open(Overlay.INFO); true }
        code == KeyEvent.KEYCODE_CHANNEL_UP -> { c.markUserAction(); d.channelStep(1); open(Overlay.INFO); true }
        code == KeyEvent.KEYCODE_CHANNEL_DOWN -> { c.markUserAction(); d.channelStep(-1); open(Overlay.INFO); true }
        code == KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE || code == KeyEvent.KEYCODE_MEDIA_PLAY || code == KeyEvent.KEYCODE_MEDIA_PAUSE -> { c.togglePause(); open(Overlay.INFO); true }
        code == KeyEvent.KEYCODE_MENU -> { open(Overlay.QUICK); true }
        code == KeyEvent.KEYCODE_DPAD_UP -> { if (live) { c.markUserAction(); d.channelStep(1) }; open(Overlay.INFO); true }
        code == KeyEvent.KEYCODE_DPAD_DOWN -> { if (live) { c.markUserAction(); d.channelStep(-1) }; open(Overlay.INFO); true }
        code == KeyEvent.KEYCODE_DPAD_LEFT -> { if (live) open(Overlay.PANEL) else { c.seekBy(-SEEK_MS); open(Overlay.INFO) }; true }
        code == KeyEvent.KEYCODE_DPAD_RIGHT -> { if (live) open(Overlay.QUICK) else { c.seekBy(SEEK_MS); open(Overlay.INFO) }; true }
        else -> false
    }
}
