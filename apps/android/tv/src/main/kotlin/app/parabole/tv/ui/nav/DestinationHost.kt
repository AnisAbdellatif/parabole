package app.parabole.tv.ui.nav

import androidx.compose.runtime.Composable
import app.parabole.shared.Destination
import app.parabole.tv.AppContainer
import app.parabole.tv.ui.guide.GuideScreen
import app.parabole.tv.ui.home.HomeScreen
import app.parabole.tv.ui.search.SearchScreen
import app.parabole.tv.ui.live.LiveScreen
import app.parabole.tv.ui.settings.SettingsScreen

@Composable
fun DestinationHost(container: AppContainer, destination: Destination) {
    when (destination) {
        Destination.HOME -> HomeScreen(container, onOpenLive = { container.destination = Destination.LIVE })
        Destination.LIVE -> LiveScreen(container, onGoSettings = { container.destination = Destination.SETTINGS })
        Destination.SETTINGS -> SettingsScreen(container)
        Destination.GUIDE -> GuideScreen(container)
        Destination.SEARCH -> SearchScreen(container)
    }
}
