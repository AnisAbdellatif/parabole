package app.parabole.tv.ui.live

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.Text
import app.parabole.shared.buildGroups
import app.parabole.tv.AppContainer
import app.parabole.tv.R
import app.parabole.tv.ui.components.EmptyState
import app.parabole.tv.ui.theme.Dimens
import app.parabole.tv.ui.theme.Palette
import uniffi.parabole_ffi.StreamItem

/** TiviMate-style Live TV: groups | channels | detail of the focused channel. */
@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun LiveScreen(container: AppContainer, onGoSettings: () -> Unit) {
    val vm = container.live
    val state by vm.state.collectAsState()
    if (state.loaded && state.sourceId == null) {
        EmptyState(R.drawable.ic_live_tv, stringResource(R.string.live_no_source_title), stringResource(R.string.live_no_source_body), action = stringResource(R.string.nav_settings), onAction = onGoSettings)
        return
    }
    val favName = stringResource(R.string.group_favorites)
    val recentName = stringResource(R.string.group_recent)
    val groups = remember(state.categories, state.favoritesCount, state.recentCount, favName, recentName) {
        buildGroups(state.categories, state.favoritesCount, state.recentCount, favName, recentName)
    }
    val listState = rememberLazyListState()
    var focusOnLoad by remember { mutableStateOf(true) }
    var focused by remember { mutableStateOf<StreamItem?>(null) }
    val nowS = rememberNowSeconds()
    val title = groups.firstOrNull { it.key == state.selectedKey }

    Box(Modifier.fillMaxSize().padding(start = 8.dp, end = Dimens.SafeH, top = Dimens.SafeV, bottom = Dimens.SafeV)) {
    Row(Modifier.fillMaxSize(), horizontalArrangement = Arrangement.spacedBy(Dimens.Gap)) {
        Spacer(Modifier.width(68.dp))
        Column(Modifier.weight(1f).fillMaxHeight()) {
            Text(title?.name.orEmpty(), style = MaterialTheme.typography.headlineSmall, maxLines = 1, modifier = Modifier.padding(start = 8.dp))
            Text(
                pluralStringResource(R.plurals.live_channels, state.total.toInt(), state.total.toInt()),
                style = MaterialTheme.typography.bodySmall, color = Palette.Muted, modifier = Modifier.padding(start = 8.dp, bottom = 4.dp),
            )
            ChannelList(
                vm, state, startId = vm.lastFocusedId, playingId = null,
                onPlay = { vm.lastFocusedId = it; container.play(it) },
                onFocusChannel = { focused = it },
                listState = listState,
                focusOnLoad = focusOnLoad,
                onFocusConsumed = { focusOnLoad = false },
                modifier = Modifier.weight(1f),
            )
        }
        val at = state.channels.indexOfFirst { it.id == focused?.id }.let { if (it >= 0) it else 0 }
        val f = state.channels.getOrNull(at)
        DetailPane(
            f, if (f != null) state.channelNumber(at) else null,
            f?.let { state.epg[it.id] }, nowS, playing = false, modifier = Modifier.width(300.dp),
        )
    }
    GroupColumn(groups, state.selectedKey, vm::selectCategory, Modifier.fillMaxHeight())
    }
}
