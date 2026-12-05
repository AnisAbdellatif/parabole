package app.parabole.tv.ui.player

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.focusRestorer
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.Text
import app.parabole.shared.LiveViewModel
import app.parabole.shared.panelStart
import app.parabole.tv.R
import app.parabole.tv.ui.live.ChannelRowItem
import app.parabole.tv.ui.live.rememberNowSeconds
import app.parabole.tv.ui.theme.Palette
import kotlinx.coroutines.flow.distinctUntilChanged

/** Left-hand channel list over the video; focus starts on the playing channel, OK tunes and closes. */
@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun ChannelPanel(vm: LiveViewModel, playingId: Long?, onPick: (Long) -> Unit, modifier: Modifier = Modifier) {
    val state by vm.state.collectAsState()
    val rows = state.channels
    val start = remember { panelStart(rows.map { it.id }, playingId) }
    val listState = rememberLazyListState(initialFirstVisibleItemIndex = (start - 2).coerceAtLeast(0))
    val nowS = rememberNowSeconds()
    val target = remember { FocusRequester() }
    LaunchedEffect(rows.isNotEmpty()) { if (rows.isNotEmpty()) runCatching { target.requestFocus() } }
    LaunchedEffect(listState) {
        snapshotFlow { listState.layoutInfo.visibleItemsInfo.mapNotNull { it.key as? Long } }.distinctUntilChanged().collect { vm.onVisible(it) }
    }
    Column(modifier.fillMaxHeight().width(500.dp).background(Palette.Scrim).padding(top = 32.dp)) {
        Text(stringResource(R.string.player_panel_title), style = MaterialTheme.typography.titleLarge, modifier = Modifier.padding(start = 32.dp, bottom = 8.dp))
        LazyColumn(
            Modifier.focusRestorer(), state = listState,
            contentPadding = PaddingValues(horizontal = 20.dp, vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            itemsIndexed(rows, key = { _, it -> it.id }) { index, item ->
                ChannelRowItem(
                    number = index + 1, item = item, slot = state.epg[item.id], nowS = nowS, playing = item.id == playingId,
                    onClick = { onPick(item.id) }, onLongClick = {}, onFocus = {},
                    modifier = if (index == start) Modifier.focusRequester(target) else Modifier, compact = true,
                )
            }
        }
    }
}
