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
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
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
import app.parabole.tv.ui.live.channelFocus
import app.parabole.tv.ui.live.channelPaging
import app.parabole.tv.ui.live.rememberNowSeconds
import app.parabole.tv.ui.live.scrollToChannel
import app.parabole.tv.ui.theme.Palette

/** Left-hand channel list over the video; focus starts on the playing channel, OK tunes and closes. */
@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun ChannelPanel(vm: LiveViewModel, playingId: Long?, onPick: (Long) -> Unit, modifier: Modifier = Modifier) {
    val state by vm.state.collectAsState()
    val rows = state.channels
    val listState = rememberLazyListState()
    val nowS = rememberNowSeconds()
    var focusedId by remember { mutableStateOf<Long?>(null) }
    var targetId by remember { mutableStateOf<Long?>(null) }
    LaunchedEffect(state.windowId, rows.isNotEmpty(), playingId) {
        if (rows.isNotEmpty() && (focusedId == null || rows.none { it.id == focusedId })) {
            targetId = rows[panelStart(rows.map { it.id }, playingId)].id
        }
    }
    val pagingKeys = channelPaging(vm, state, listState, focusedId, targetId) { targetId = it }
    scrollToChannel(rows, listState, targetId)
    Column(modifier.fillMaxHeight().width(500.dp).background(Palette.Scrim).padding(top = 32.dp)) {
        Text(stringResource(R.string.player_panel_title), style = MaterialTheme.typography.titleLarge, modifier = Modifier.padding(start = 32.dp, bottom = 8.dp))
        LazyColumn(
            pagingKeys.focusRestorer(), state = listState,
            contentPadding = PaddingValues(horizontal = 20.dp, vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            itemsIndexed(rows, key = { _, it -> it.id }) { index, item ->
                ChannelRowItem(
                    number = state.channelNumber(index), item = item, slot = state.epg[item.id], nowS = nowS, playing = item.id == playingId,
                    onClick = { onPick(item.id) }, onLongClick = {}, onFocus = { focusedId = item.id },
                    modifier = channelFocus(listState, item.id, targetId == item.id) { targetId = null }, compact = true,
                )
            }
        }
    }
}
