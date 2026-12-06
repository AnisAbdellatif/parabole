package app.parabole.shared

import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.withContext
import uniffi.parabole_ffi.CategoryItem
import uniffi.parabole_ffi.GuidePage
import uniffi.parabole_ffi.CoreEvent
import uniffi.parabole_ffi.CoreException
import uniffi.parabole_ffi.MediaKind
import uniffi.parabole_ffi.NowNextItem
import uniffi.parabole_ffi.ParaboleCore
import uniffi.parabole_ffi.PasteGuess
import uniffi.parabole_ffi.SourceDraft
import uniffi.parabole_ffi.SourceItem
import uniffi.parabole_ffi.StreamItem
import uniffi.parabole_ffi.StreamPage
import uniffi.parabole_ffi.detectPaste

/** A core error reduced to scrubbed text (the Rust side already removed URLs and credentials). */
class CoreFailure(val kind: Kind, val text: String) : Exception(text) {
    enum class Kind { INVALID, NETWORK, STORAGE, NOT_FOUND, CLOSED }
}

internal fun CoreException.toFailure(): CoreFailure = when (this) {
    is CoreException.Invalid -> CoreFailure(CoreFailure.Kind.INVALID, detail)
    is CoreException.Network -> CoreFailure(CoreFailure.Kind.NETWORK, detail)
    is CoreException.Storage -> CoreFailure(CoreFailure.Kind.STORAGE, detail)
    is CoreException.NotFound -> CoreFailure(CoreFailure.Kind.NOT_FOUND, "not found")
    is CoreException.Closed -> CoreFailure(CoreFailure.Kind.CLOSED, "app is closing")
}

/** Every core call runs on [io]; core exceptions surface as [CoreFailure]. */
class CoreRepository(
    private val provider: () -> ParaboleCore,
    val events: Flow<CoreEvent>,
    private val io: CoroutineDispatcher = Dispatchers.IO,
) {
    suspend fun <T> call(block: (ParaboleCore) -> T): T = withContext(io) {
        try {
            block(provider())
        } catch (e: CoreException) {
            throw e.toFailure()
        }
    }

    suspend fun sources(): List<SourceItem> = call { it.sources() }
    suspend fun addSource(draft: SourceDraft): Long = call { it.addSource(draft) }
    suspend fun deleteSource(id: Long) = call { it.deleteSource(id) }
    suspend fun refresh(id: Long) = call { it.refresh(id) }
    suspend fun refreshAll() = call { it.refreshAll() }
    suspend fun detect(text: String): PasteGuess = withContext(io) { detectPaste(text) }

    suspend fun categories(source: Long): List<CategoryItem> = call { it.categories(source, MediaKind.LIVE) }
    suspend fun streams(source: Long, category: String, offset: Long, limit: Long): StreamPage =
        call {
            it.selectCategory(source, MediaKind.LIVE, category)
            it.streams(source, MediaKind.LIVE, category, offset, limit)
        }
    suspend fun favorites(offset: Long, limit: Long): StreamPage = call { it.favorites(MediaKind.LIVE, offset, limit) }
    suspend fun recent(limit: Long): List<StreamItem> = call { it.recent(MediaKind.LIVE, limit) }
    suspend fun continueWatching(limit: Long): List<StreamItem> = call { it.continueWatching(limit) }
    suspend fun search(query: String, seq: Long) = call { it.search(query, seq.toULong()) }
    suspend fun epgSlots(ids: List<Long>, now: Long): Map<Long, EpgSlot> = call { core ->
        core.epgSlots(ids, now).associate { slot ->
            val current = slot.current
            slot.stream to EpgSlot(
                nowTitle = current?.title,
                nowStart = current?.start,
                nowEnd = current?.end,
                nextTitle = slot.nextTitle,
                nextStart = slot.nextStart,
                description = current?.description?.takeIf { it.isNotBlank() },
                fetchedAt = now,
            )
        }
    }
    suspend fun guidePage(source: Long, category: String, page: Long, laterHours: Long): GuidePage = call { it.guidePage(source, category, page, laterHours) }
    suspend fun setFavorite(streamId: Long, on: Boolean) = call { it.setFavorite(streamId, on) }
    suspend fun nowNext(ids: List<Long>): List<NowNextItem> = call { it.nowNext(ids) }

    suspend fun play(streamId: Long) = call { it.play(streamId) }
    suspend fun stop() = call { it.stop() }
}
