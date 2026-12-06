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
private const val PAGE_SIZE = 100L
private const val RELOAD_LIMIT = 500L

private fun pageStart(index: Long) = index / PAGE_SIZE * PAGE_SIZE

data class LiveUiState(
    val sourceId: Long? = null,
    val categories: List<CategoryItem> = emptyList(),
    val favoritesCount: Long = 0,
    val recentCount: Long = 0,
    val selectedKey: String? = null,
    val channels: List<StreamItem> = emptyList(),
    val windowStart: Long = 0,
    val windowId: Long = 0,
    val total: Long = 0,
    val loading: Boolean = false,
    val loaded: Boolean = false,
    val epg: Map<Long, EpgSlot> = emptyMap(),
    val error: String? = null,
) {
    val windowEnd: Long get() = windowStart + channels.size
    fun channelNumber(index: Int): Long = windowStart + index + 1
    fun channelAt(index: Long): StreamItem? =
        if (index in windowStart until windowEnd) channels[(index - windowStart).toInt()] else null
}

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
        scope.launch {
            lock.withLock {
                val cur = state.value
                if (key == cur.selectedKey && cur.loaded) return@withLock
                if (!isPseudoCategory(key) && cur.categories.none { it.key == key }) return@withLock
                resetWindow(cur.sourceId, key)
                reloadWindow()
            }
        }
    }

    suspend fun loadAdjacent(observed: LiveUiState, before: Boolean) = lock.withLock {
        val cur = state.value
        if (observed.windowId != cur.windowId || cur.channels.isEmpty()) return@withLock
        if (before && observed.windowStart == cur.windowStart && cur.windowStart > 0) {
            extendWindow(cur, before = true)
        } else if (!before && observed.windowEnd == cur.windowEnd && cur.windowEnd < cur.total) {
            extendWindow(cur, before = false)
        }
    }

    /** Returns the stable ID at an absolute zero-based index, fetching only its page on a miss. */
    suspend fun ensureLoaded(index: Long, windowId: Long = state.value.windowId): Long? = lock.withLock {
        val cur = state.value
        if (cur.windowId != windowId) return@withLock null
        loadChannel(cur, index)
    }

    private suspend fun loadChannel(cur: LiveUiState, index: Long): Long? {
        if (index !in 0 until cur.total) return null
        cur.channelAt(index)?.let { return it.id }
        val key = cur.selectedKey ?: return null
        loadRows {
            val page = fetch(cur.sourceId, key, pageStart(index), PAGE_SIZE)
            if (index < page.total) replaceWindow(page) else reloadWindowRows(cur, key)
        }
        return state.value.channelAt(index)?.id
    }

    private suspend fun extendWindow(cur: LiveUiState, before: Boolean) {
        val key = cur.selectedKey ?: return
        val offset = if (before) cur.windowStart - PAGE_SIZE else cur.windowEnd
        loadRows {
            val page = fetch(cur.sourceId, key, offset, PAGE_SIZE)
            val ids = cur.channels.mapTo(HashSet()) { it.id }
            if (page.total != cur.total || page.rows.isEmpty() || page.rows.any { it.id in ids }) {
                reloadWindowRows(cur, key)
            } else {
                mutable.update {
                    if (before) it.copy(channels = page.rows + it.channels, windowStart = page.offset)
                    else it.copy(channels = it.channels + page.rows)
                }
            }
        }
    }

    private suspend fun loadRows(load: suspend () -> Unit) {
        mutable.update { it.copy(loading = true, error = null) }
        try {
            load()
        } catch (e: CoreFailure) {
            mutable.update { it.copy(error = e.text) }
        } finally {
            mutable.update { it.copy(loading = false, loaded = true) }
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
                    val count = repo.favorites(0, 1).total
                    mutable.update { it.copy(favoritesCount = count) }
                    reloadWindow()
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

    /** Steps in the selected category, wrapping only at its true ends. */
    suspend fun neighbor(current: Long, delta: Int): Long? = lock.withLock {
        val cur = state.value
        val i = cur.channels.indexOfFirst { it.id == current }
        if (i < 0 || cur.total == 0L) return@withLock null
        val index = (cur.windowStart + i + delta).mod(cur.total)
        // A failed read is not a reason to step in a different category.
        val target = loadChannel(cur, index) ?: return@withLock current
        lastFocusedId = target
        target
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
                mutable.value = LiveUiState(loaded = true, windowId = state.value.windowId + 1)
                return@withLock
            }
            val cats = repo.categories(source)
            val favs = repo.favorites(0, 1).total
            val recent = repo.recent(100).size.toLong()
            val keep = state.value
            val special = keep.selectedKey?.takeIf { it == FAVORITES_KEY || it == RECENT_KEY }
            val key = special ?: keep.selectedKey?.takeIf { k -> cats.any { it.key == k } } ?: cats.firstOrNull()?.key
            if (source != keep.sourceId || key != keep.selectedKey) resetWindow(source, key)
            mutable.update { it.copy(categories = cats, favoritesCount = favs, recentCount = recent) }
            reloadWindow()
        } catch (e: CoreFailure) {
            mutable.update { it.copy(error = e.text, loaded = true) }
        }
    }

    private fun resetWindow(source: Long?, key: String?) = mutable.update {
        it.copy(sourceId = source, selectedKey = key, channels = emptyList(), windowStart = 0,
            windowId = it.windowId + 1, total = 0, loaded = false, loading = key != null, error = null)
    }

    private suspend fun reloadWindow() {
        val cur = state.value
        val key = cur.selectedKey
        if (key == null) mutable.update { it.copy(loaded = true) }
        else loadRows {
            reloadWindowRows(cur, key)
            val window = state.value
            PLog.i("live channels=${window.channels.size} total=${window.total}")
        }
    }

    private suspend fun reloadWindowRows(cur: LiveUiState, key: String) {
        val limit = pageStart(cur.channels.size + PAGE_SIZE - 1).coerceIn(PAGE_SIZE, RELOAD_LIMIT)
        val focused = cur.channels.indexOfFirst { it.id == lastFocusedId }.coerceAtLeast(0)
        val start = maxOf(cur.windowStart, pageStart(cur.windowStart + focused) - limit + PAGE_SIZE)
        val page = fetch(cur.sourceId, key, start, limit)
        replaceWindow(if (page.rows.isEmpty() && start > 0 && page.total > 0) {
            fetch(cur.sourceId, key, pageStart(page.total - 1), limit)
        } else page)
    }

    private fun replaceWindow(page: StreamPage) = mutable.update {
        it.copy(channels = page.rows, windowStart = if (page.total == 0L) 0 else page.offset,
            windowId = it.windowId + 1, total = page.total)
    }

    private suspend fun fetch(source: Long?, key: String, offset: Long, limit: Long): StreamPage = when (key) {
        FAVORITES_KEY -> repo.favorites(offset, limit)
        RECENT_KEY -> repo.recent(500).let { StreamPage(it.drop(offset.toInt()).take(limit.toInt()), it.size.toLong(), offset) }
        else -> repo.streams(source ?: 0, key, offset, limit)
    }
}
