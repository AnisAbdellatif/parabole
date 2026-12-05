package app.parabole.tv.ui.home

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.focusRestorer
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.Text
import app.parabole.tv.AppContainer
import app.parabole.tv.R
import app.parabole.tv.ui.components.EmptyState
import app.parabole.tv.ui.components.SkeletonRows
import app.parabole.tv.ui.components.tryRequest
import app.parabole.tv.ui.theme.Dimens
import app.parabole.tv.ui.theme.Palette
import uniffi.parabole_ffi.StreamItem

@Composable
fun HomeScreen(container: AppContainer, onOpenLive: () -> Unit) {
    val state by container.home.state.collectAsState()
    LaunchedEffect(Unit) { container.home.refresh() }
    if (!state.loaded) {
        SkeletonRows(3, 120.dp, Modifier.padding(Dimens.Safe))
        return
    }
    if (state.isEmpty) {
        EmptyState(R.drawable.ic_history, stringResource(R.string.home_empty_title), stringResource(R.string.home_empty_body), action = stringResource(R.string.home_empty_action), onAction = onOpenLive)
        return
    }
    val shelves = listOf(
        R.string.home_continue to state.continueWatching,
        R.string.home_recent to state.recent,
        R.string.home_favorites to state.favorites,
    ).filter { it.second.isNotEmpty() }
    var focused by remember { mutableStateOf<StreamItem?>(null) }
    val first = remember { FocusRequester() }
    LaunchedEffect(shelves.size) { first.tryRequest() }
    Column(Modifier.fillMaxSize().padding(start = Dimens.SafeH - Dimens.RailWidth.coerceAtMost(Dimens.SafeH), end = Dimens.SafeH, top = Dimens.SafeV)) {
        Hero(focused)
        LazyColumn(Modifier.fillMaxSize().focusRestorer(), state = rememberLazyListState(), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            items(shelves, key = { it.first }) { (title, rows) ->
                Shelf(title, rows, container, onFocus = { focused = it }, firstRequester = if (title == shelves.first().first) first else null)
            }
        }
    }
}

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
private fun Hero(item: StreamItem?) {
    Column(Modifier.fillMaxWidth().height(96.dp), verticalArrangement = Arrangement.Center) {
        Text(item?.name.orEmpty(), style = MaterialTheme.typography.headlineMedium, maxLines = 1)
        Text(item?.let { subtitleOf(it) }.orEmpty(), style = MaterialTheme.typography.bodyLarge, color = Palette.Muted, maxLines = 1)
    }
}

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
private fun Shelf(titleRes: Int, rows: List<StreamItem>, container: AppContainer, onFocus: (StreamItem) -> Unit, firstRequester: FocusRequester?) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(stringResource(titleRes), style = MaterialTheme.typography.titleMedium, color = Palette.Muted)
        LazyRow(
            Modifier.focusRestorer(),
            horizontalArrangement = Arrangement.spacedBy(Dimens.Gap),
            contentPadding = androidx.compose.foundation.layout.PaddingValues(vertical = 12.dp, horizontal = 4.dp),
        ) {
            items(rows, key = { it.id }) { item ->
                val m = if (firstRequester != null && item.id == rows.first().id) Modifier.focusRequester(firstRequester) else Modifier
                ShelfCard(item, onClick = { container.play(item.id) }, onFocus = onFocus, modifier = m)
            }
        }
    }
}
