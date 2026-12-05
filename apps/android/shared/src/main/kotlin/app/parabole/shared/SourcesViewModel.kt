package app.parabole.shared

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import uniffi.parabole_ffi.CoreEvent
import uniffi.parabole_ffi.SourceDraft
import uniffi.parabole_ffi.SourceItem
import uniffi.parabole_ffi.SourceKindItem

/** Never holds credentials: only what the core reports (`SourceItem`) and the scrubbed paste status line. */
data class SourcesUiState(
    val sources: List<SourceItem> = emptyList(),
    val loaded: Boolean = false,
    val pasteStatus: String? = null,
    val pasteKind: SourceKindItem? = null,
    val pasteUser: String? = null,
    val adding: Boolean = false,
    val error: String? = null,
)

class SourcesViewModel(private val repo: CoreRepository, private val scope: CoroutineScope) {
    private val mutable = MutableStateFlow(SourcesUiState())
    val state: StateFlow<SourcesUiState> = mutable.asStateFlow()
    private val refreshing = HashSet<Long>()
    private var pasteJob: Job? = null

    init {
        scope.launch(start = CoroutineStart.UNDISPATCHED) { repo.events.collect { onEvent(it) } }
        scope.launch { reload() }
    }

    private suspend fun onEvent(event: CoreEvent) {
        when (event) {
            is CoreEvent.SourcesChanged -> reload()
            is CoreEvent.RefreshStarted -> {
                refreshing.add(event.source)
                mutable.update { it.copy(sources = it.sources.mark()) }
            }
            is CoreEvent.RefreshDone -> {
                refreshing.remove(event.source)
                event.error?.let { text -> mutable.update { it.copy(error = text) } }
                reload()
            }
            is CoreEvent.Error -> mutable.update { it.copy(error = event.detail) }
            else -> Unit
        }
    }

    private fun List<SourceItem>.mark() = map { it.copy(refreshing = it.refreshing || it.id in refreshing) }

    private suspend fun reload() {
        try {
            val items = repo.sources().mark()
            mutable.update { it.copy(sources = items, loaded = true) }
        } catch (e: CoreFailure) {
            mutable.update { it.copy(error = e.text, loaded = true) }
        }
    }

    /** Live status line while the user pastes; the password is parsed but never exposed. */
    fun onPaste(text: String) {
        pasteJob?.cancel()
        if (text.isBlank()) {
            mutable.update { it.copy(pasteStatus = null, pasteKind = null, pasteUser = null) }
            return
        }
        pasteJob = scope.launch {
            val guess = repo.detect(text)
            mutable.update { it.copy(pasteStatus = guess.status, pasteKind = guess.kind, pasteUser = guess.username.ifBlank { null }) }
        }
    }

    fun add(pasted: String, name: String) {
        scope.launch {
            mutable.update { it.copy(adding = true, error = null) }
            val guess = repo.detect(pasted)
            val kind = guess.kind
            if (kind == null) {
                mutable.update { it.copy(adding = false, error = guess.status) }
                return@launch
            }
            val draft = SourceDraft(name.trim().ifEmpty { defaultName(guess.url) }, kind, guess.url, guess.username, guess.password, null)
            try {
                repo.addSource(draft)
                mutable.update { it.copy(adding = false, pasteStatus = null, pasteKind = null, pasteUser = null) }
            } catch (e: CoreFailure) {
                mutable.update { it.copy(adding = false, error = e.text) }
            }
        }
    }

    fun refresh(id: Long) = act { repo.refresh(id) }
    fun refreshAll() = act { repo.refreshAll() }
    fun delete(id: Long) = act { repo.deleteSource(id) }
    fun dismissError() = mutable.update { it.copy(error = null) }

    private fun act(block: suspend () -> Unit) {
        scope.launch {
            try {
                block()
            } catch (e: CoreFailure) {
                mutable.update { it.copy(error = e.text) }
            }
        }
    }

    private fun defaultName(url: String): String =
        runCatching { java.net.URI(url).host }.getOrNull()?.takeIf { it.isNotBlank() } ?: "Playlist"
}
