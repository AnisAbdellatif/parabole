package app.parabole.player.mpv

import android.content.Context
import android.util.Base64
import java.io.File
import java.security.KeyStore
import java.security.cert.X509Certificate

/** mpv's TLS wants a PEM file; this writes the device's trusted roots once so `tls-verify=yes` can stay on. */
internal object CaBundle {
    // shortcut: written once and never refreshed, so roots added by an OS update appear only after a cache clear.
    fun file(context: Context): File? {
        val out = File(context.cacheDir, "mpv-ca.pem")
        if (out.length() > 0) return out
        return runCatching {
            val store = KeyStore.getInstance("AndroidCAStore").apply { load(null) }
            out.bufferedWriter().use { w ->
                for (alias in store.aliases()) {
                    val cert = store.getCertificate(alias) as? X509Certificate ?: continue
                    w.write("-----BEGIN CERTIFICATE-----\n")
                    w.write(Base64.encodeToString(cert.encoded, Base64.NO_WRAP).chunked(64).joinToString("\n"))
                    w.write("\n-----END CERTIFICATE-----\n")
                }
            }
            out
        }.getOrNull()
    }
}
