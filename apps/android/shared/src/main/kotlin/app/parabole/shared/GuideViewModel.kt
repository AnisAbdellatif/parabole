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
import uniffi.parabole_ffi.CoreEvent
import uniffi.parabole_ffi.GridRow
import uniffi.parabole_ffi.GridTick

data class GuideUiState(
    val categoryName: String? = null,
    val rows: List<GridRow> = emptyList(),
    val ticks: List<GridTick> = emptyList(),
    val nowMarker: Float? = null,
    val windowLabel: String = "",
    val total: Long = 0,
    val laterHours: Long = 0,
    val loading: Boolean = false,
    val loaded: Boolean = false,
    val error: String? = null,
)

const val GUIDE_STEP_HOURS = 3L
const val GUIDE_MAX_LATER_HOURS = 24L

/** Timeline grid for one category: pages of channels from `guidePage`, shifted in 3 h steps. */
class GuideViewModel(private val repo: CoreRepository, private val scope: CoroutineScope) {
    private val mutable = MutableStateFlow(GuideUiState())
    val state: StateFlow<GuideUiState> = mutable.asStateFlow()
    private val lock = Mutex()
    private var source: Long? = null
    private var category: String? = null
    private var nextPage = 0L

    init {
        scope.launch(start = CoroutineStart.UNDISPATCHED) {
            repo.events.collect { if (it is CoreEvent.EpgChanged && source != null) reload(state.value.laterHours) }
        }
    }

    /** Shows [sourceId]'s guide; [preferredKey] is the Live group when it is a real category, else the first one. */
    fun open(sourceId: Long?, preferredKey: String?) {
        if (sourceId == null) {
            mutable.value = GuideUiState(loaded = true)
            return
        }
        if (sourceId == source && state.value.loaded) return
        scope.launch {
            lock.withLock {
                mutable.value = GuideUiState(loading = true)
                try {
                    val cats = repo.categories(sourceId)
                    val pick = cats.firstOrNull { it.key == preferredKey } ?: cats.firstOrNull()
                    source = sourceId
                    category = pick?.key
                    mutable.update { it.copy(categoryName = pick?.name) }
                    if (pick != null) loadPage(0L, reset = true) else mutable.update { it.copy(loading = false, loaded = true) }
                } catch (e: CoreFailure) {
                    mutable.update { it.copy(loading = false, loaded = true, error = e.text) }
                }
            }
        }
    }

    fun shiftLater(deltaHours: Long) {
        val to = (state.value.laterHours + deltaHours).coerceIn(0, GUIDE_MAX_LATER_HOURS)
        if (to != state.value.laterHours) scope.launch { reload(to) }
    }

    fun loadMore() {
        val s = state.value
        if (s.loading || !s.loaded || s.rows.size >= s.total) return
        scope.launch { lock.withLock { loadPage(nextPage, reset = false) } }
    }

    fun retry() {
        scope.launch { reload(state.value.laterHours) }
    }

    private suspend fun reload(later: Long) = lock.withLock {
        nextPage = 0
        mutable.update { it.copy(laterHours = later, error = null) }
        loadPage(0L, reset = true)
    }

    private suspend fun loadPage(page: Long, reset: Boolean) {
        val src = source ?: return
        val key = category ?: return
        mutable.update { it.copy(loading = true, error = null) }
        try {
            val p = repo.guidePage(src, key, page, state.value.laterHours)
            nextPage = page + 1
            mutable.update {
                it.copy(
                    rows = if (reset) p.rows else it.rows + p.rows,
                    ticks = p.ticks, nowMarker = p.nowMarker, windowLabel = p.windowLabel, total = p.total,
                    loading = false, loaded = true,
                )
            }
        } catch (e: CoreFailure) {
            mutable.update { it.copy(loading = false, loaded = true, error = e.text) }
        }
    }
}
