package app.parabole.tv.ui.search

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusDirection
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.focusRestorer
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.Text
import app.parabole.tv.AppContainer
import app.parabole.tv.R
import app.parabole.tv.ui.components.EmptyState
import app.parabole.tv.ui.components.ErrorState
import app.parabole.tv.ui.components.SkeletonRows
import app.parabole.tv.ui.components.secondaryColor
import app.parabole.tv.ui.components.tryRequest
import app.parabole.tv.ui.live.ChannelRowItem
import app.parabole.tv.ui.live.rememberNowSeconds
import app.parabole.tv.ui.theme.Dimens
import app.parabole.tv.ui.theme.Palette

/** Left: the query field. Right: matching channels; OK plays. Older queries never overwrite newer results. */
@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun SearchScreen(container: AppContainer) {
    val vm = container.search
    val state by vm.state.collectAsState()
    val focus = LocalFocusManager.current
    val field = remember { FocusRequester() }
    var focused by remember { mutableStateOf(false) }
    val nowS = rememberNowSeconds()
    val results = remember { FocusRequester() }
    LaunchedEffect(Unit) { if (state.rows.isNotEmpty()) results.tryRequest() else field.tryRequest() }
    Row(Modifier.fillMaxSize().padding(start = 28.dp, end = Dimens.SafeH, top = Dimens.SafeV, bottom = Dimens.SafeV), horizontalArrangement = Arrangement.spacedBy(Dimens.GapLarge)) {
        Column(Modifier.width(340.dp).fillMaxHeight(), verticalArrangement = Arrangement.spacedBy(Dimens.Gap)) {
            Text(stringResource(R.string.search_title), style = MaterialTheme.typography.headlineSmall)
            Box(
                Modifier.fillMaxWidth().border(BorderStroke(if (focused) Dimens.FocusBorder else 1.dp, if (focused) Palette.Accent else Palette.SurfaceHigh), RoundedCornerShape(Dimens.RowRadius))
                    .padding(horizontal = 20.dp, vertical = 16.dp),
            ) {
                BasicTextField(
                    value = state.query, onValueChange = vm::onQuery, singleLine = true,
                    textStyle = TextStyle(color = Color.White, fontSize = MaterialTheme.typography.titleLarge.fontSize),
                    cursorBrush = SolidColor(Palette.Accent),
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                    keyboardActions = KeyboardActions(onSearch = { focus.moveFocus(FocusDirection.Right) }),
                    modifier = Modifier.fillMaxWidth().focusRequester(field).onFocusChanged { focused = it.isFocused },
                    decorationBox = { inner ->
                        if (state.query.isEmpty()) Text(stringResource(R.string.search_hint), style = MaterialTheme.typography.titleLarge, color = secondaryColor())
                        inner()
                    },
                )
            }
        }
        Box(Modifier.weight(1f).fillMaxHeight()) {
            when {
                state.error != null -> ErrorState(state.error!!, onRetry = { vm.onQuery(state.query) })
                state.rows.isNotEmpty() -> LazyColumn(Modifier.focusRequester(results).focusRestorer(), verticalArrangement = Arrangement.spacedBy(8.dp), contentPadding = androidx.compose.foundation.layout.PaddingValues(6.dp)) {
                    itemsIndexed(state.rows, key = { _, it -> it.id }) { i, item ->
                        ChannelRowItem(i + 1L, item, null, nowS, false, onClick = { container.play(item.id) }, onLongClick = {}, onFocus = {}, compact = true)
                    }
                }
                state.searching -> SkeletonRows(5, 68.dp, Modifier.padding(6.dp))
                state.noResults -> EmptyState(R.drawable.ic_search, stringResource(R.string.search_none_title), stringResource(R.string.search_none_body), focusAction = false)
                else -> EmptyState(R.drawable.ic_search, stringResource(R.string.search_prompt_title), stringResource(R.string.search_prompt_body), focusAction = false)
            }
        }
    }
}
