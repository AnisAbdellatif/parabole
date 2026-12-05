package app.parabole.tv.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.Text
import app.parabole.tv.AppContainer
import app.parabole.tv.R
import app.parabole.tv.ui.components.FocusSurface
import app.parabole.tv.ui.components.tryRequest
import app.parabole.tv.ui.theme.Dimens

private val sections = listOf(R.string.set_sources, R.string.set_playback, R.string.set_about)

/** Left section list (selecting on focus) and the section on the right. */
@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun SettingsScreen(container: AppContainer) {
    var section by remember { mutableIntStateOf(0) }
    val first = remember { FocusRequester() }
    LaunchedEffect(Unit) { first.tryRequest() }
    Row(Modifier.fillMaxSize().padding(start = 28.dp, end = Dimens.SafeH, top = Dimens.SafeV, bottom = Dimens.SafeV), horizontalArrangement = Arrangement.spacedBy(Dimens.GapLarge)) {
        Column(Modifier.width(260.dp).fillMaxHeight(), verticalArrangement = Arrangement.spacedBy(Dimens.GapSmall)) {
            Text(stringResource(R.string.nav_settings), style = MaterialTheme.typography.headlineSmall, modifier = Modifier.padding(bottom = 12.dp))
            sections.forEachIndexed { i, label ->
                FocusSurface(
                    onClick = { section = i }, selected = section == i,
                    modifier = Modifier.fillMaxWidth().then(if (i == 0) Modifier.focusRequester(first) else Modifier).onFocusChanged { if (it.isFocused) section = i },
                ) { Text(stringResource(label), Modifier.padding(horizontal = 20.dp, vertical = 14.dp), style = MaterialTheme.typography.titleMedium) }
            }
        }
        Column(Modifier.weight(1f).fillMaxHeight()) {
            when (section) {
                0 -> SourcesSection(container.sources, sectionList = first)
                1 -> PlaybackSection(container.settings, container.engines.available, container.activeEngine)
                else -> AboutSection()
            }
        }
    }
}
