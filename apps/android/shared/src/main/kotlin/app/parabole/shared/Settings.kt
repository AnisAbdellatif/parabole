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
    fun getString(key: String): String?
    fun putString(key: String, value: String)
}

class InMemorySettings : SettingsStore {
    private val map = HashMap<String, Any>()
    override fun getBoolean(key: String, default: Boolean) = map[key] as? Boolean ?: default
    override fun putBoolean(key: String, value: Boolean) { map[key] = value }
    override fun getLong(key: String, default: Long) = map[key] as? Long ?: default
    override fun putLong(key: String, value: Long) { map[key] = value }
    override fun getString(key: String) = map[key] as? String
    override fun putString(key: String, value: String) { map[key] = value }
}

/** Typed view of the store. `resumeLast` and `playerEngine` are observable: the settings screen shows them. */
class AppSettings(private val store: SettingsStore) {
    private val resume = MutableStateFlow(store.getBoolean(RESUME_LAST, false))
    val resumeLast: StateFlow<Boolean> = resume.asStateFlow()

    fun setResumeLast(on: Boolean) {
        store.putBoolean(RESUME_LAST, on)
        resume.value = on
    }

    private val engine = MutableStateFlow(PlayerEngineId.fromKey(store.getString(PLAYER_ENGINE)))
    val playerEngine: StateFlow<PlayerEngineId> = engine.asStateFlow()

    fun setPlayerEngine(id: PlayerEngineId) {
        store.putString(PLAYER_ENGINE, id.key)
        engine.value = id
    }

    var lastChannel: Long?
        get() = store.getLong(LAST_CHANNEL, NONE).takeIf { it != NONE }
        set(value) = store.putLong(LAST_CHANNEL, value ?: NONE)

    private companion object {
        const val RESUME_LAST = "resume_last"
        const val PLAYER_ENGINE = "player_engine"
        const val LAST_CHANNEL = "last_channel"
        const val NONE = -1L
    }
}
