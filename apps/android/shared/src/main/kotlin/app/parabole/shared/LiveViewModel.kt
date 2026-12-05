package app.parabole.shared

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import uniffi.parabole_ffi.CategoryItem
import uniffi.parabole_ffi.CoreEvent
import uniffi.parabole_ffi.StreamItem
import uniffi.parabole_ffi.StreamPage

const val FAVORITES_KEY = "\u0000favorites"
const val RECENT_KEY = "\u0000recent"

fun isPseudoCategory(key: String) = key == FAVORITES_KEY || key == RECENT_KEY
const val PAGE_SIZE = 100L

data class LiveUiState(
    val sourceId: Long? = null,
    val categories: List<CategoryItem> = emptyList(),
    val favoritesCount: Long = 0,
    val recentCount: Long = 0,
    val selectedKey: String? = null,
    val channels: List<StreamItem> = emptyList(),
    val total: Long = 0,
    val loading: Boolean = false,
    val loaded: Boolean = false,
    val epg: Map<Long, EpgSlot> = emptyMap(),
    val error: String? = null,
)

/** One row of the group column; Favorites and Recently watched come first. */
data class GroupEntry(val key: String, val name: String, val count: Long)

fun buildGroups(cats: List<CategoryItem>, favorites: Long, recent: Long, favoritesName: String, recentName: String): List<GroupEntry> =
    listOf(GroupEntry(FAVORITES_KEY, favoritesName, favorites), GroupEntry(RECENT_KEY, recentName, recent)) +
        cats.map { GroupEntry(it.key, it.name, it.count) }

/** Live channels of the first source: groups, channels paged 100 at a time, now/next for what is visible. */
class LiveViewModel(
    private val repo: CoreRepository,
    private val scope: CoroutineScope,
    private val clock: () -> Long = { System.currentTimeMillis() / 1000 },
    private val debounceMs: Long = 200,
) {
    private val mutable = MutableStateFlow(LiveUiState())
    val state: StateFlow<LiveUiState> = mutable.asStateFlow()
    private val lock = Mutex()
    private val epgCache = EpgCache(clock)
    private var visible: List<Long> = emptyList()
    private var visibleJob: Job? = null

    /** Last channel the user focused or played: lets screens restore position after the player closes. */
    @Volatile
    var lastFocusedId: Long? = null

    init {
        scope.launch(start = CoroutineStart.UNDISPATCHED) { repo.events.collect { onEvent(it) } }
        scope.launch { reload() }
    }

    private suspend fun onEvent(event: CoreEvent) {
        when (event) {
            is CoreEvent.SourcesChanged, is CoreEvent.RefreshDone -> reload()
            is CoreEvent.EpgChanged -> {
                epgCache.clear()
                mutable.update { it.copy(epg = emptyMap()) }
                fetchEpg(visible)
            }
            else -> Unit
        }
    }

    fun selectCategory(key: String) {
        if (key == state.value.selectedKey && state.value.loaded) return
        scope.launch { lock.withLock { loadFirst(key, keep = 0) } }
    }

    fun loadMore() {
        val s = state.value
        if (s.loading || !s.loaded || s.channels.size >= s.total) return
        scope.launch { lock.withLock { loadNextPage() } }
    }

    /** Loads pages until [index] exists (type-ahead jumps); false when the list is shorter. */
    suspend fun ensureLoaded(index: Int): Boolean = lock.withLock {
        while (state.value.channels.size <= index && state.value.channels.size < state.value.total) {
            if (!loadNextPage()) break
        }
        index in state.value.channels.indices
    }

    private suspend fun loadNextPage(): Boolean {
        val cur = state.value
        val key = cur.selectedKey ?: return false
        if (cur.channels.size >= cur.total) return false
        mutable.update { it.copy(loading = true) }
        return try {
            val page = fetch(cur.sourceId, key, cur.channels.size.toLong(), PAGE_SIZE)
            mutable.update { st ->
                val known = st.channels.mapTo(HashSet()) { it.id }
                st.copy(channels = st.channels + page.rows.filter { it.id !in known }, total = page.total, loading = false)
            }
            page.rows.isNotEmpty()
        } catch (e: CoreFailure) {
            mutable.update { it.copy(loading = false, error = e.text) }
            false
        }
    }

    /** Optimistic flip, then write and reload the loaded range so the list matches the database. */
    fun toggleFavorite(streamId: Long) {
        val cur = state.value.channels.firstOrNull { it.id == streamId } ?: return
        val on = !cur.favorite
        mutable.update { st -> st.copy(channels = st.channels.map { if (it.id == streamId) it.copy(favorite = on) else it }) }
        scope.launch {
            lock.withLock {
                try {
                    repo.setFavorite(streamId, on)
                    val st = state.value
                    mutable.update { it.copy(favoritesCount = repo.favorites(0, 1).total) }
                    st.selectedKey?.let { loadFirst(it, keep = st.channels.size) }
                } catch (e: CoreFailure) {
                    mutable.update { st ->
                        st.copy(error = e.text, channels = st.channels.map { if (it.id == streamId) it.copy(favorite = !on) else it })
                    }
                }
            }
        }
    }

    /** The rows on screen: now/next is fetched for the ones not known yet, after a short pause in scrolling. */
    fun onVisible(ids: List<Long>) {
        visible = ids
        visibleJob?.cancel()
        visibleJob = scope.launch {
            delay(debounceMs)
            fetchEpg(ids)
        }
    }

    /** The loaded channel `delta` rows from [current], wrapping inside the loaded range. */
    fun neighbor(current: Long, delta: Int): Long? {
        val rows = state.value.channels
        val i = rows.indexOfFirst { it.id == current }
        if (i < 0 || rows.isEmpty()) return null
        return rows[Math.floorMod(i + delta, rows.size)].id
    }

    fun dismissError() = mutable.update { it.copy(error = null) }

    fun reloadNow() {
        scope.launch { reload() }
    }

    private suspend fun fetchEpg(ids: List<Long>) {
        val need = epgCache.missing(ids.distinct().take(60))
        if (need.isEmpty()) return
        try {
            val got = repo.epgSlots(need, clock())
            epgCache.put(got)
            mutable.update { it.copy(epg = epgCache.snapshot()) }
        } catch (e: CoreFailure) {
            mutable.update { it.copy(error = e.text) }
        }
    }

    private suspend fun reload() = lock.withLock {
        try {
            val source = repo.sources().firstOrNull()?.id
            if (source == null) {
                mutable.value = LiveUiState(loaded = true)
                return@withLock
            }
            val cats = repo.categories(source)
            val favs = repo.favorites(0, 1).total
            val recent = repo.recent(100).size.toLong()
            val keep = state.value
            val special = keep.selectedKey?.takeIf { it == FAVORITES_KEY || it == RECENT_KEY }
            val key = special ?: keep.selectedKey?.takeIf { k -> cats.any { it.key == k } } ?: cats.firstOrNull()?.key
            mutable.update { it.copy(sourceId = source, categories = cats, favoritesCount = favs, recentCount = recent, selectedKey = key) }
            if (key == null) mutable.update { it.copy(channels = emptyList(), total = 0, loaded = true) } else loadFirst(key, keep.channels.size)
        } catch (e: CoreFailure) {
            mutable.update { it.copy(error = e.text, loaded = true) }
        }
    }

    private suspend fun loadFirst(key: String, keep: Int) {
        val limit = keep.toLong().coerceIn(PAGE_SIZE, 500)
        mutable.update { it.copy(selectedKey = key, loading = true, error = null, channels = if (it.selectedKey == key) it.channels else emptyList()) }
        try {
            val page = fetch(state.value.sourceId, key, 0, limit)
            mutable.update { it.copy(channels = page.rows, total = page.total, loading = false, loaded = true) }
            PLog.i("live channels=${page.rows.size} total=${page.total}")
        } catch (e: CoreFailure) {
            mutable.update { it.copy(loading = false, loaded = true, error = e.text) }
        }
    }

    private suspend fun fetch(source: Long?, key: String, offset: Long, limit: Long): StreamPage = when (key) {
        FAVORITES_KEY -> repo.favorites(offset, limit)
        RECENT_KEY -> repo.recent(500).let { StreamPage(it.drop(offset.toInt()).take(limit.toInt()), it.size.toLong(), offset) }
        else -> repo.streams(source ?: 0, key, offset, limit)
    }
}
