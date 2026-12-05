package app.parabole.shared

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/** Key-value storage behind the app settings; SharedPreferences on Android, a map in JVM tests. */
interface SettingsStore {
    fun getBoolean(key: String, default: Boolean): Boolean
    fun putBoolean(key: String, value: Boolean)
    fun getLong(key: String, default: Long): Long
    fun putLong(key: String, value: Long)
}

class InMemorySettings : SettingsStore {
    private val map = HashMap<String, Any>()
    override fun getBoolean(key: String, default: Boolean) = map[key] as? Boolean ?: default
    override fun putBoolean(key: String, value: Boolean) { map[key] = value }
    override fun getLong(key: String, default: Long) = map[key] as? Long ?: default
    override fun putLong(key: String, value: Long) { map[key] = value }
}

/** Typed view of the store. Only `resumeLast` is observable: the settings screen shows it. */
class AppSettings(private val store: SettingsStore) {
    private val resume = MutableStateFlow(store.getBoolean(RESUME_LAST, false))
    val resumeLast: StateFlow<Boolean> = resume.asStateFlow()

    fun setResumeLast(on: Boolean) {
        store.putBoolean(RESUME_LAST, on)
        resume.value = on
    }

    var lastChannel: Long?
        get() = store.getLong(LAST_CHANNEL, NONE).takeIf { it != NONE }
        set(value) = store.putLong(LAST_CHANNEL, value ?: NONE)

    private companion object {
        const val RESUME_LAST = "resume_last"
        const val LAST_CHANNEL = "last_channel"
        const val NONE = -1L
    }
}
