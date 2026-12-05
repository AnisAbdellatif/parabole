package app.parabole.tv.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.Tab
import androidx.tv.material3.TabRow
import androidx.tv.material3.Text
import app.parabole.tv.AppContainer

private val tabs = listOf("Live", "Sources")

/** Tabs Live | Sources; the player is a full-screen destination while a controller exists. */
@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun AppNav(container: AppContainer) {
    val player = container.player
    if (player != null) {
        PlayerScreen(container, player)
        return
    }
    val sources by container.sources.state.collectAsState()
    var tab by remember { mutableIntStateOf(-1) }
    LaunchedEffect(sources.loaded) {
        if (sources.loaded && tab < 0) tab = if (sources.sources.isEmpty()) 1 else 0
    }
    Column(Modifier.fillMaxSize().background(Color(0xFF0B1015)).padding(SafeArea)) {
        Row(Modifier.padding(bottom = 12.dp), horizontalArrangement = Arrangement.Start, verticalAlignment = Alignment.CenterVertically) {
            TabRow(selectedTabIndex = tab.coerceAtLeast(0)) {
                tabs.forEachIndexed { i, title ->
                    Tab(selected = tab == i, onFocus = { tab = i }, onClick = { tab = i }) {
                        Text(title, Modifier.padding(horizontal = 24.dp, vertical = 8.dp))
                    }
                }
            }
        }
        when (tab) {
            0 -> LiveScreen(container)
            1 -> SourcesScreen(container.sources)
        }
    }
}
