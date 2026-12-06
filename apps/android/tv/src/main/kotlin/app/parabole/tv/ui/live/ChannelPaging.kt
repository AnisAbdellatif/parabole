package app.parabole.tv.ui.live

import android.view.KeyEvent
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.nativeKeyCode
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import app.parabole.shared.LiveUiState
import app.parabole.shared.LiveViewModel
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import uniffi.parabole_ffi.StreamItem

@Composable
internal fun scrollToChannel(rows: List<StreamItem>, list: LazyListState, id: Long?) {
    val index = if (id == null) -1 else rows.indexOfFirst { it.id == id }
    LaunchedEffect(list, id, index) {
        if (index >= 0 && list.layoutInfo.visibleItemsInfo.none { it.key == id }) list.requestScrollToItem(index)
    }
}

@Composable
internal fun channelFocus(list: LazyListState, id: Long, requested: Boolean, onFocused: () -> Unit): Modifier {
    val focus = remember { FocusRequester() }
    if (requested) LaunchedEffect(list, id) {
        snapshotFlow { list.layoutInfo.visibleItemsInfo.any { it.key == id } }.first { it }
        if (focus.requestFocus()) onFocused()
    }
    return Modifier.focusRequester(focus)
}

@Composable
internal fun channelPaging(
    vm: LiveViewModel, state: LiveUiState, list: LazyListState, focusedId: Long?, targetId: Long?, onTarget: (Long) -> Unit,
): Modifier {
    val scope = rememberCoroutineScope()
    val latestFocus by rememberUpdatedState(focusedId)
    val latestTarget by rememberUpdatedState(targetId)
    val setTarget by rememberUpdatedState(onTarget)
    LaunchedEffect(vm, list) {
        var previousWindow = -1L
        var previousStart = -1L
        var previousEnd = -1L
        var previousFirst = -1L
        var previousOffset = 0
        snapshotFlow { list.layoutInfo.visibleItemsInfo }.collect { visible ->
            val cur = vm.state.value
            val first = visible.firstOrNull() ?: return@collect
            val last = visible.last()
            if (cur.channels.getOrNull(first.index)?.id != first.key || cur.channels.getOrNull(last.index)?.id != last.key) return@collect
            vm.onVisible(visible.mapNotNull { it.key as? Long })
            val absolute = cur.windowStart + first.index
            val moved = if (absolute != previousFirst) absolute.compareTo(previousFirst) else previousOffset.compareTo(first.offset)
            val sameRows = cur.windowId == previousWindow && cur.windowStart == previousStart && cur.windowEnd == previousEnd
            previousWindow = cur.windowId
            previousStart = cur.windowStart
            previousEnd = cur.windowEnd
            previousFirst = absolute
            previousOffset = first.offset
            // Only user movement within a laid-out window can trigger prefetch.
            if (sameRows && latestTarget == null) {
                if (moved < 0 && first.index < 20) vm.loadAdjacent(cur, before = true)
                if (moved > 0 && last.index >= cur.channels.size - 20) vm.loadAdjacent(cur, before = false)
            }
        }
    }
    return Modifier.onPreviewKeyEvent { e ->
        val step = when (e.key.nativeKeyCode) {
            KeyEvent.KEYCODE_DPAD_UP -> -1
            KeyEvent.KEYCODE_DPAD_DOWN -> 1
            else -> 0
        }
        if (e.type != KeyEventType.KeyDown || step == 0 || focusedId == null || targetId != null) return@onPreviewKeyEvent false
        val before = step < 0
        val edge = if (before) state.channels.firstOrNull() else state.channels.lastOrNull()
        val index = if (before) state.windowStart - 1 else state.windowEnd
        if (edge?.id != focusedId || index !in 0 until state.total) return@onPreviewKeyEvent false
        scope.launch {
            vm.loadAdjacent(state, before)
            val cur = vm.state.value
            if (cur.windowId == state.windowId && latestFocus == focusedId && latestTarget == null) {
                cur.channelAt(index)?.let { setTarget(it.id) }
            }
        }
        true
    }
}
