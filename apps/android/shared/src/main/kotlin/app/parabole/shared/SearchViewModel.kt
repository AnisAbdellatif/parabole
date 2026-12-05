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
import uniffi.parabole_ffi.CoreEvent
import uniffi.parabole_ffi.StreamItem

data class SearchUiState(
    val query: String = "",
    val rows: List<StreamItem> = emptyList(),
    val searching: Boolean = false,
    val error: String? = null,
) {
    val noResults get() = query.trim().length >= MIN_QUERY && !searching && error == null && rows.isEmpty()
}

const val MIN_QUERY = 2

/** Debounced channel search; every query gets a sequence number and results of older ones are dropped. */
class SearchViewModel(private val repo: CoreRepository, private val scope: CoroutineScope, private val debounceMs: Long = 250) {
    private val mutable = MutableStateFlow(SearchUiState())
    val state: StateFlow<SearchUiState> = mutable.asStateFlow()
    private var seq = 0L
    private var job: Job? = null

    init {
        scope.launch(start = CoroutineStart.UNDISPATCHED) {
            repo.events.collect { e ->
                if (e is CoreEvent.SearchResults && e.seq.toLong() == seq) mutable.update { it.copy(rows = e.rows, searching = false) }
            }
        }
    }

    fun onQuery(text: String) {
        job?.cancel()
        val mine = ++seq
        val q = text.trim()
        if (q.length < MIN_QUERY) {
            mutable.value = SearchUiState(query = text)
            return
        }
        mutable.update { it.copy(query = text, searching = true, error = null) }
        job = scope.launch {
            delay(debounceMs)
            try {
                repo.search(q, mine)
            } catch (e: CoreFailure) {
                if (mine == seq) mutable.update { it.copy(searching = false, error = e.text) }
            }
        }
    }
}
