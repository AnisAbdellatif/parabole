package app.parabole.tv.ui.live

import android.os.SystemClock
import android.view.KeyEvent
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.focusRestorer
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.nativeKeyCode
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import app.parabole.shared.EpgSlot
import app.parabole.shared.FAVORITES_KEY
import app.parabole.shared.LiveUiState
import app.parabole.shared.LiveViewModel
import app.parabole.shared.RECENT_KEY
import app.parabole.shared.TypeAhead
import app.parabole.tv.R
import app.parabole.tv.ui.components.Chip
import app.parabole.tv.ui.components.EmptyState
import app.parabole.tv.ui.components.ErrorState
import app.parabole.tv.ui.components.SkeletonRows
import app.parabole.tv.ui.theme.Palette
import kotlinx.coroutines.delay
import uniffi.parabole_ffi.StreamItem

private const val JUMP_IDLE_MS = 800L

/** Channel rows of the selected group. [startId] gets the initial focus (last focused or playing channel). */
@Composable
fun ChannelList(
    vm: LiveViewModel,
    state: LiveUiState,
    startId: Long?,
    playingId: Long?,
    onPlay: (Long) -> Unit,
    onFocusChannel: (StreamItem) -> Unit,
    listState: LazyListState,
    focusOnLoad: Boolean,
    onFocusConsumed: () -> Unit,
    modifier: Modifier = Modifier,
    compact: Boolean = false,
) {
    val rows = state.channels
    if (rows.isEmpty()) {
        EmptyOrLoading(vm, state, modifier)
        return
    }
    val nowS = rememberNowSeconds()
    val typeAhead = remember(state.sourceId, state.selectedKey) { TypeAhead(JUMP_IDLE_MS) }
    var typed by remember(typeAhead) { mutableStateOf("") }
    var jumpTarget by remember(typeAhead) { mutableStateOf<Long?>(null) }
    var menuFor by remember(typeAhead) { mutableStateOf<StreamItem?>(null) }
    var focusedId by remember(typeAhead) { mutableStateOf<Long?>(null) }
    var focusedIndex by remember(typeAhead) { mutableStateOf(0L) }
    var ownsFocus by remember(typeAhead) { mutableStateOf(false) }
    val focused = rows.firstOrNull { it.id == focusedId }
    val restoreFocus = ownsFocus && focusedId != null && focused == null
    val pagingKeys = channelPaging(vm, state, listState, focusedId, jumpTarget, onTarget = { jumpTarget = it })

    LaunchedEffect(typeAhead) {
        if (focusOnLoad) {
            jumpTarget = rows.firstOrNull { it.id == startId }?.id ?: rows.first().id
            onFocusConsumed()
        } else listState.requestScrollToItem(0)
    }
    LaunchedEffect(state.windowId) {
        if (restoreFocus && jumpTarget == null) {
            jumpTarget = state.channelAt(focusedIndex.coerceIn(state.windowStart, state.windowEnd - 1))?.id
        }
    }
    LaunchedEffect(typeAhead, typed) {
        if (typed.isEmpty()) return@LaunchedEffect
        delay(JUMP_IDLE_MS)
        val index = (typed.toLongOrNull() ?: 0) - 1
        val current = vm.state.value
        val target = if (current.sourceId == state.sourceId && current.selectedKey == state.selectedKey) {
            vm.ensureLoaded(index, current.windowId)
        } else null
        typeAhead.reset()
        typed = ""
        if (target != null) jumpTarget = target
    }
    scrollToChannel(rows, listState, jumpTarget)

    Box(
        modifier.then(pagingKeys).onPreviewKeyEvent { e ->
            val code = e.key.nativeKeyCode
            val digit = when (code) {
                in KeyEvent.KEYCODE_0..KeyEvent.KEYCODE_9 -> code - KeyEvent.KEYCODE_0
                in KeyEvent.KEYCODE_NUMPAD_0..KeyEvent.KEYCODE_NUMPAD_9 -> code - KeyEvent.KEYCODE_NUMPAD_0
                else -> -1
            }
            when {
                e.type != KeyEventType.KeyDown -> false
                digit >= 0 -> {
                    val now = SystemClock.uptimeMillis()
                    typeAhead.push(digit, now)
                    typed = typeAhead.pending(now)
                    true
                }
                code == KeyEvent.KEYCODE_MENU -> { menuFor = focused; focused != null }
                else -> false
            }
        },
    ) {
        LazyColumn(
            Modifier.onFocusChanged { ownsFocus = it.hasFocus }.focusRestorer(),
            state = listState,
            contentPadding = PaddingValues(vertical = 6.dp, horizontal = 6.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            itemsIndexed(rows, key = { _, it -> it.id }) { index, item ->
                ChannelRowItem(
                    number = state.channelNumber(index),
                    item = item,
                    slot = state.epg[item.id],
                    nowS = nowS,
                    playing = item.id == playingId,
                    onClick = { onPlay(item.id) },
                    onLongClick = { menuFor = item },
                    onFocus = {
                        focusedId = item.id
                        focusedIndex = state.windowStart + index
                        vm.lastFocusedId = item.id
                        onFocusChannel(item)
                    },
                    modifier = channelFocus(listState, item.id, jumpTarget == item.id) { jumpTarget = null },
                    compact = compact,
                )
            }
        }
        if (typed.isNotEmpty()) {
            Chip(stringResource(R.string.live_jump, typed), Modifier.align(Alignment.TopEnd).padding(12.dp), container = Palette.Accent, content = Palette.OnAccent)
        }
    }
    menuFor?.let { item ->
        ChannelMenu(item, onPlay = { onPlay(item.id) }, onFavorite = { vm.toggleFavorite(item.id) }, onDismiss = { menuFor = null })
    }
}

@Composable
private fun EmptyOrLoading(vm: LiveViewModel, state: LiveUiState, modifier: Modifier) {
    when {
        state.error != null && state.loaded -> ErrorState(state.error!!, onRetry = { vm.dismissError(); vm.reloadNow() }, modifier = modifier)
        !state.loaded || state.loading -> SkeletonRows(6, 84.dp, modifier.padding(6.dp))
        else -> {
            val body = when (state.selectedKey) {
                FAVORITES_KEY -> R.string.live_empty_favorites
                RECENT_KEY -> R.string.live_empty_recent
                else -> R.string.live_empty_group
            }
            EmptyState(R.drawable.ic_live_tv, stringResource(R.string.live_empty_title), stringResource(body), modifier, focusAction = false)
        }
    }
}
