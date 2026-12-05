package app.parabole.tv.ui.nav

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import app.parabole.shared.startDestination
import app.parabole.tv.AppContainer
import app.parabole.tv.ui.player.PlayerScreen
import app.parabole.tv.ui.settings.AddSourceDialog
import app.parabole.tv.ui.settings.WelcomeScreen
import androidx.compose.runtime.remember

/** Root: the player is full screen while a controller exists; with no sources the welcome screen; else drawer + destination. */
@Composable
fun AppNav(container: AppContainer) {
    val player = container.player
    if (player != null) {
        PlayerScreen(container, player)
        return
    }
    val sources by container.sources.state.collectAsState()
    if (!sources.loaded) return
    if (sources.sources.isEmpty()) {
        var adding by remember { mutableStateOf(false) }
        WelcomeScreen(onAdd = { adding = true })
        if (adding) AddSourceDialog(container.sources, onDismiss = { adding = false })
        return
    }
    val destination = container.destination
    if (destination == null) {
        LaunchedEffect(Unit) { container.destination = startDestination(true, container.settings.lastChannel) }
        return
    }
    LaunchedEffect(Unit) {
        // cold start only: the container remembers it already resumed
        container.resumeLastChannelOnce()
    }
    MainScaffold(container, destination, onDestination = { container.destination = it })
}

