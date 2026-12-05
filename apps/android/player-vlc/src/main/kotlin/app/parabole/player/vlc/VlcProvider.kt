package app.parabole.player.vlc

import android.content.Context
import app.parabole.shared.DeviceProfile
import app.parabole.shared.PlayerEngine

/** Looked up by name from `:tv`, so a build without this module still compiles. */
object VlcProvider {
    @JvmStatic
    fun create(context: Context): PlayerEngine = VlcEngine(context.applicationContext, DeviceProfile.isEmulator, DeviceProfile.isWeak(context))
}
