package app.parabole.shared

/** Debug-only trace sink. Never pass URLs or credentials. The app installs a sink only in debuggable builds. */
object PLog {
    @Volatile
    var sink: ((String) -> Unit)? = null

    fun i(message: String) {
        sink?.invoke(message)
    }
}
