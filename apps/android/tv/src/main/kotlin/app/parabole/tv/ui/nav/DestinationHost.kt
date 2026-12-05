package app.parabole.tv.ui.nav

import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import app.parabole.shared.Destination
import app.parabole.tv.AppContainer
import app.parabole.tv.R
import app.parabole.tv.ui.components.EmptyState

@Composable
fun DestinationHost(container: AppContainer, destination: Destination) {
    when (destination) {
        else -> EmptyState(R.drawable.ic_info, stringResource(R.string.coming_title), stringResource(R.string.coming_body))
    }
}
