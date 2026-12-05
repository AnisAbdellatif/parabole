package app.parabole.tv.ui

import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.focusRestorer
import androidx.compose.ui.unit.dp
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.Text
import app.parabole.shared.FAVORITES_KEY
import app.parabole.tv.AppContainer

private const val PREFETCH = 15

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun LiveScreen(container: AppContainer, autoFocus: Boolean) {
    val vm = container.live
    val state by vm.state.collectAsState()
    val sources by container.sources.state.collectAsState()
    val listState = rememberLazyListState()
    val firstChannel = remember { FocusRequester() }
    var focusedOnce by remember { mutableStateOf(false) }

    // Items are composed after this effect starts, so the request needs a few frames; skipped when the user is on the tab row.
    LaunchedEffect(state.channels.firstOrNull()?.id) {
        if (autoFocus && state.channels.isNotEmpty() && !focusedOnce) {
            repeat(10) {
                withFrameNanos { }
                if (!focusedOnce) focusedOnce = firstChannel.tryRequest()
            }
        }
    }
    LaunchedEffect(listState, state.channels.size) {
        snapshotFlow { listState.layoutInfo.visibleItemsInfo.map { it.index } }.collect { visible ->
            val last = visible.lastOrNull() ?: return@collect
            if (last >= state.channels.size - PREFETCH) vm.loadMore()
            vm.onVisible(visible.mapNotNull { state.channels.getOrNull(it)?.id })
        }
    }

    if (sources.loaded && sources.sources.isEmpty()) {
        Text("No source yet. Open the Sources tab to add a playlist.", color = Muted, style = MaterialTheme.typography.bodyMedium)
        return
    }
    Row(Modifier.fillMaxSize(), horizontalArrangement = Arrangement.spacedBy(24.dp)) {
        LazyColumn(
            Modifier.width(300.dp).fillMaxHeight().focusRestorer().focusGroup(),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            item(key = FAVORITES_KEY) {
                FocusSurface(onClick = { vm.selectCategory(FAVORITES_KEY) }, selected = state.selectedKey == FAVORITES_KEY) {
                    Text("★ Favorites", Modifier.padding(16.dp, 10.dp))
                }
            }
            items(state.categories, key = { it.key }) { c ->
                FocusSurface(onClick = { vm.selectCategory(c.key) }, selected = state.selectedKey == c.key) {
                    Text("${c.name} (${c.count})", Modifier.padding(16.dp, 10.dp), maxLines = 1)
                }
            }
        }
        Column(Modifier.weight(1f).fillMaxHeight()) {
            if (state.loaded && !state.loading && state.channels.isEmpty()) {
                Text(
                    if (state.selectedKey == FAVORITES_KEY) "No favorites yet. Press Menu on a channel to add one." else "No channels.",
                    color = Muted,
                )
            }
            state.error?.let { Text(it, color = Accent) }
            LazyColumn(
                Modifier.fillMaxSize().focusRestorer().focusGroup(),
                state = listState,
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                items(state.channels, key = { it.id }) { ch ->
                    val epg = state.nowNext[ch.id]
                    ChannelRow(
                        channel = ch,
                        now = epg?.now ?: ch.now,
                        next = epg?.next ?: ch.next,
                        onPlay = { container.play(ch.id) },
                        onFavorite = { vm.toggleFavorite(ch.id) },
                        modifier = if (ch.id == state.channels.first().id) Modifier.focusRequester(firstChannel) else Modifier,
                    )
                }
            }
        }
    }
}
