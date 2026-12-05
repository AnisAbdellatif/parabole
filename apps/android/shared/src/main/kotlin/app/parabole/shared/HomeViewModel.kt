package app.parabole.shared

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import uniffi.parabole_ffi.CoreEvent
import uniffi.parabole_ffi.StreamItem

const val SHELF_SIZE = 30L

data class HomeUiState(
    val continueWatching: List<StreamItem> = emptyList(),
    val recent: List<StreamItem> = emptyList(),
    val favorites: List<StreamItem> = emptyList(),
    val loaded: Boolean = false,
    val error: String? = null,
) {
    val isEmpty get() = continueWatching.isEmpty() && recent.isEmpty() && favorites.isEmpty()
}

/** Home shelves; call [refresh] whenever Home becomes visible (playing changes recents and progress). */
class HomeViewModel(private val repo: CoreRepository, private val scope: CoroutineScope) {
    private val mutable = MutableStateFlow(HomeUiState())
    val state: StateFlow<HomeUiState> = mutable.asStateFlow()

    init {
        scope.launch(start = CoroutineStart.UNDISPATCHED) {
            repo.events.collect { if (it is CoreEvent.SourcesChanged || it is CoreEvent.RefreshDone) load() }
        }
        refresh()
    }

    fun refresh() {
        scope.launch { load() }
    }

    private suspend fun load() {
        try {
            val cont = repo.continueWatching(SHELF_SIZE)
            val recent = repo.recent(SHELF_SIZE)
            val favs = repo.favorites(0, SHELF_SIZE).rows
            mutable.update { HomeUiState(cont, recent, favs, loaded = true) }
        } catch (e: CoreFailure) {
            mutable.update { it.copy(loaded = true, error = e.text) }
        }
    }
}
