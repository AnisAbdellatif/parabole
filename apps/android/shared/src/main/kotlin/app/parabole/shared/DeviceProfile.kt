package app.parabole.shared

import android.app.ActivityManager
import android.content.Context
import android.os.Build

/** Facts engines tune themselves with: emulators have broken hardware video codecs, weak boxes need cheaper decoding. */
object DeviceProfile {
    val isEmulator: Boolean = Build.FINGERPRINT.startsWith("generic") || Build.FINGERPRINT.contains("emulator") ||
        Build.HARDWARE == "goldfish" || Build.HARDWARE == "ranchu"

    fun isWeak(context: Context): Boolean {
        val am = context.getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager
        return am.isLowRamDevice || Runtime.getRuntime().availableProcessors() <= 2
    }
}
