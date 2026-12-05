package app.parabole.tv.ui.nav

import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import app.parabole.shared.Destination
import app.parabole.tv.AppContainer
import app.parabole.tv.R
import app.parabole.tv.ui.components.EmptyState
import app.parabole.tv.ui.home.HomeScreen
import app.parabole.tv.ui.live.LiveScreen
import app.parabole.tv.ui.settings.SettingsScreen

@Composable
fun DestinationHost(container: AppContainer, destination: Destination) {
    when (destination) {
        Destination.HOME -> HomeScreen(container, onOpenLive = { container.destination = Destination.LIVE })
        Destination.LIVE -> LiveScreen(container, onGoSettings = { container.destination = Destination.SETTINGS })
        Destination.SETTINGS -> SettingsScreen(container)
        else -> EmptyState(R.drawable.ic_info, stringResource(R.string.coming_title), stringResource(R.string.coming_body))
    }
}
