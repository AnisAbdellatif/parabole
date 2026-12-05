package app.parabole.player.mpv

import android.content.Context
import app.parabole.shared.DeviceProfile
import app.parabole.shared.PlayerEngine

/** Looked up by name from `:tv`, so a build without this module still compiles. */
object MpvProvider {
    @JvmStatic
    fun create(context: Context): PlayerEngine = MpvEngine(context.applicationContext, DeviceProfile.isEmulator, DeviceProfile.isWeak(context))
}
