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
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.focusRestorer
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
import kotlinx.coroutines.flow.distinctUntilChanged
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
    val typeAhead = remember { TypeAhead(JUMP_IDLE_MS) }
    var typed by remember { mutableStateOf("") }
    var jumpTarget by remember { mutableStateOf<Int?>(null) }
    var menuFor by remember { mutableStateOf<StreamItem?>(null) }
    var focused by remember { mutableStateOf<StreamItem?>(null) }

    LaunchedEffect(state.selectedKey) {
        val i = if (focusOnLoad) rows.indexOfFirst { it.id == startId }.coerceAtLeast(0) else 0
        listState.scrollToItem(i)
        if (focusOnLoad) {
            jumpTarget = i
            onFocusConsumed()
        }
    }
    LaunchedEffect(listState) {
        snapshotFlow {
            val info = listState.layoutInfo
            Triple(info.visibleItemsInfo.mapNotNull { it.key as? Long }, info.visibleItemsInfo.lastOrNull()?.index ?: 0, info.totalItemsCount)
        }.distinctUntilChanged().collect { (ids, last, size) ->
            vm.onVisible(ids)
            if (last >= size - 20) vm.loadMore()
        }
    }
    LaunchedEffect(typed) {
        if (typed.isEmpty()) return@LaunchedEffect
        delay(JUMP_IDLE_MS)
        val index = (typed.toIntOrNull() ?: 1) - 1
        typed = ""
        typeAhead.reset()
        if (vm.ensureLoaded(index)) {
            listState.scrollToItem(index)
            jumpTarget = index
        }
    }

    Box(
        modifier.onPreviewKeyEvent { e ->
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
            Modifier.focusRestorer(),
            state = listState,
            contentPadding = PaddingValues(vertical = 6.dp, horizontal = 6.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            itemsIndexed(rows, key = { _, it -> it.id }) { index, item ->
                val focus = remember { FocusRequester() }
                LaunchedEffect(jumpTarget) { if (jumpTarget == index) { focus.requestFocus(); jumpTarget = null } }
                ChannelRowItem(
                    number = index + 1,
                    item = item,
                    slot = state.epg[item.id],
                    nowS = nowS,
                    playing = item.id == playingId,
                    onClick = { onPlay(item.id) },
                    onLongClick = { menuFor = item },
                    onFocus = { focused = item; vm.lastFocusedId = item.id; onFocusChannel(item) },
                    modifier = Modifier.focusRequester(focus),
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
