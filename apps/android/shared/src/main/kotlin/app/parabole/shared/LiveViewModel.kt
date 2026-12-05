package app.parabole.shared

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import uniffi.parabole_ffi.CategoryItem
import uniffi.parabole_ffi.CoreEvent
import uniffi.parabole_ffi.NowNextItem
import uniffi.parabole_ffi.StreamItem
import uniffi.parabole_ffi.StreamPage

const val FAVORITES_KEY = "\u0001favorites"
const val PAGE_SIZE = 100L

data class LiveUiState(
    val sourceId: Long? = null,
    val categories: List<CategoryItem> = emptyList(),
    val selectedKey: String? = null,
    val channels: List<StreamItem> = emptyList(),
    val total: Long = 0,
    val loading: Boolean = false,
    val loaded: Boolean = false,
    val nowNext: Map<Long, NowNextItem> = emptyMap(),
    val error: String? = null,
)

/** Live channels of the first source: categories on the left, channels paged 100 at a time. */
class LiveViewModel(private val repo: CoreRepository, private val scope: CoroutineScope) {
    private val mutable = MutableStateFlow(LiveUiState())
    val state: StateFlow<LiveUiState> = mutable.asStateFlow()
    private val lock = Mutex()

    init {
        scope.launch(start = CoroutineStart.UNDISPATCHED) { repo.events.collect { onEvent(it) } }
        scope.launch { reload() }
    }

    private suspend fun onEvent(event: CoreEvent) {
        when (event) {
            is CoreEvent.SourcesChanged, is CoreEvent.RefreshDone -> reload()
            is CoreEvent.EpgChanged -> refreshNowNext(state.value.channels.map { it.id }, force = true)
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
        scope.launch {
            lock.withLock {
                val cur = state.value
                val key = cur.selectedKey ?: return@withLock
                if (cur.channels.size >= cur.total) return@withLock
                mutable.update { it.copy(loading = true) }
                try {
                    val page = fetch(cur.sourceId, key, cur.channels.size.toLong(), PAGE_SIZE)
                    mutable.update { st ->
                        val known = st.channels.mapTo(HashSet()) { it.id }
                        st.copy(channels = st.channels + page.rows.filter { it.id !in known }, total = page.total, loading = false)
                    }
                } catch (e: CoreFailure) {
                    mutable.update { it.copy(loading = false, error = e.text) }
                }
            }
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
                    st.selectedKey?.let { loadFirst(it, keep = st.channels.size) }
                } catch (e: CoreFailure) {
                    mutable.update { st ->
                        st.copy(error = e.text, channels = st.channels.map { if (it.id == streamId) it.copy(favorite = !on) else it })
                    }
                }
            }
        }
    }

    /** Fetches now/next for ids the list shows; the page rows carry a snapshot, this keeps it fresh. */
    fun onVisible(ids: List<Long>) {
        val known = state.value.nowNext
        val missing = ids.filter { it !in known }
        if (missing.isNotEmpty()) scope.launch { refreshNowNext(missing, force = false) }
    }

    /** The loaded channel `delta` rows from [current], wrapping inside the loaded range. */
    fun neighbor(current: Long, delta: Int): Long? {
        val rows = state.value.channels
        val i = rows.indexOfFirst { it.id == current }
        if (i < 0 || rows.isEmpty()) return null
        return rows[Math.floorMod(i + delta, rows.size)].id
    }

    fun dismissError() = mutable.update { it.copy(error = null) }

    private suspend fun refreshNowNext(ids: List<Long>, force: Boolean) {
        if (ids.isEmpty()) return
        try {
            val items = ids.chunked(200).flatMap { repo.nowNext(it) }
            mutable.update { st ->
                val base = if (force) emptyMap() else st.nowNext
                st.copy(nowNext = base + items.associateBy { it.stream })
            }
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
            val keep = state.value
            val key = keep.selectedKey?.takeIf { k -> k == FAVORITES_KEY || cats.any { it.key == k } } ?: cats.firstOrNull()?.key
            mutable.update { it.copy(sourceId = source, categories = cats, selectedKey = key) }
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
            mutable.update { it.copy(channels = page.rows, total = page.total, loading = false, loaded = true, nowNext = emptyMap()) }
            PLog.i("live channels=${page.rows.size} total=${page.total}")
        } catch (e: CoreFailure) {
            mutable.update { it.copy(loading = false, loaded = true, error = e.text) }
        }
    }

    private suspend fun fetch(source: Long?, key: String, offset: Long, limit: Long): StreamPage =
        if (key == FAVORITES_KEY) repo.favorites(offset, limit) else repo.streams(source ?: 0, key, offset, limit)
}
