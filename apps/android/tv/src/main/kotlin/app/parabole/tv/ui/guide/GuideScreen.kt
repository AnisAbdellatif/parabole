package app.parabole.tv.ui.guide

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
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
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.focusRestorer
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.Text
import app.parabole.shared.GUIDE_STEP_HOURS
import app.parabole.shared.GuideUiState
import app.parabole.shared.GuideViewModel
import app.parabole.shared.isPseudoCategory
import app.parabole.tv.AppContainer
import app.parabole.tv.R
import app.parabole.tv.ui.components.EmptyState
import app.parabole.tv.ui.components.ErrorState
import app.parabole.tv.ui.components.PButton
import app.parabole.tv.ui.components.SkeletonRows
import app.parabole.tv.ui.components.secondaryColor
import app.parabole.tv.ui.components.tryRequest
import app.parabole.tv.ui.theme.Dimens
import app.parabole.tv.ui.theme.Palette
import uniffi.parabole_ffi.GridBlock
import uniffi.parabole_ffi.GridRow

/** Timeline grid of the current Live group: channels down, the next hours across, a marker at "now". */
@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun GuideScreen(container: AppContainer) {
    val vm = container.guide
    val live by container.live.state.collectAsState()
    val state by vm.state.collectAsState()
    LaunchedEffect(live.sourceId, live.loaded) {
        if (live.loaded) vm.open(live.sourceId, live.selectedKey?.takeUnless { isPseudoCategory(it) })
    }
    when {
        state.error != null && state.rows.isEmpty() -> ErrorState(state.error!!, onRetry = vm::retry)
        !state.loaded || (state.loading && state.rows.isEmpty()) -> SkeletonRows(7, RowHeight, Modifier.padding(Dimens.Safe))
        state.rows.isEmpty() -> EmptyState(R.drawable.ic_guide, stringResource(R.string.guide_empty_title), stringResource(R.string.guide_empty_body))
        else -> Grid(vm, state, container::play)
    }
}

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
private fun Grid(vm: GuideViewModel, state: GuideUiState, play: (Long) -> Unit) {
    var focusedRow by remember { mutableStateOf<GridRow?>(null) }
    var focusedBlock by remember { mutableStateOf<GridBlock?>(null) }
    val listState = rememberLazyListState()
    val first = remember { FocusRequester() }
    LaunchedEffect(state.rows.isNotEmpty()) { first.tryRequest() }
    LaunchedEffect(listState, state.rows.size) {
        snapshotFlow { listState.layoutInfo.visibleItemsInfo.lastOrNull()?.index ?: 0 }.collect { if (it >= state.rows.size - 6) vm.loadMore() }
    }
    BoxWithConstraints(Modifier.fillMaxSize().padding(start = 28.dp, end = Dimens.SafeH, top = Dimens.SafeV, bottom = Dimens.SafeV)) {
        val timeline = maxWidth - NameWidth
        Column(Modifier.fillMaxSize()) {
            Header(vm, state)
            Ruler(state, timeline)
            Box(Modifier.weight(1f).fillMaxWidth()) {
                LazyColumn(Modifier.fillMaxSize().focusRestorer(), state = listState, verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    itemsIndexed(state.rows, key = { _, r -> r.id }) { i, row ->
                        GuideRowItem(
                            row, timeline, onPlay = { play(row.id) },
                            onFocusBlock = { r, b -> focusedRow = r; focusedBlock = b },
                            modifier = if (i == 0) Modifier.focusRequester(first) else Modifier,
                        )
                    }
                }
                state.nowMarker?.let { Box(Modifier.offset(x = NameWidth + timeline * it).width(2.dp).fillMaxHeight().background(Palette.Accent)) }
            }
            Detail(focusedRow, focusedBlock)
        }
    }
}

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
private fun Header(vm: GuideViewModel, state: GuideUiState) {
    Row(Modifier.fillMaxWidth().padding(bottom = 8.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(Dimens.Gap)) {
        Column(Modifier.weight(1f)) {
            Text(stringResource(R.string.guide_title) + (state.categoryName?.let { " · $it" } ?: ""), style = MaterialTheme.typography.headlineSmall, maxLines = 1)
            Text(state.windowLabel, style = MaterialTheme.typography.bodyMedium, color = secondaryColor())
        }
        PButton(stringResource(R.string.guide_earlier), { vm.shiftLater(-GUIDE_STEP_HOURS) }, enabled = state.laterHours > 0, icon = R.drawable.ic_arrow_up)
        PButton(stringResource(R.string.guide_later), { vm.shiftLater(GUIDE_STEP_HOURS) }, icon = R.drawable.ic_arrow_down)
    }
}

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
private fun Ruler(state: GuideUiState, timeline: androidx.compose.ui.unit.Dp) {
    Box(Modifier.fillMaxWidth().height(30.dp)) {
        state.ticks.forEach { t ->
            Text(t.label, Modifier.offset(x = NameWidth + timeline * t.pos).padding(start = 6.dp), style = MaterialTheme.typography.bodySmall, color = if (t.major) androidx.compose.ui.graphics.Color.White else secondaryColor(), maxLines = 1)
        }
    }
}

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
private fun Detail(row: GridRow?, block: GridBlock?) {
    Row(Modifier.fillMaxWidth().height(48.dp).padding(top = 8.dp), horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically) {
        val title = block?.title ?: row?.name.orEmpty()
        Text(title, style = MaterialTheme.typography.titleMedium, maxLines = 1, modifier = Modifier.weight(1f, fill = false))
        block?.let { Text(it.time, style = MaterialTheme.typography.titleMedium, color = secondaryColor(), maxLines = 1) }
        Text(stringResource(R.string.guide_hint), style = MaterialTheme.typography.bodyMedium, color = secondaryColor(), maxLines = 1)
    }
}
