package app.parabole.tv.ui.settings

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.background
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import app.parabole.tv.R
import app.parabole.tv.ui.components.EmptyState
import app.parabole.tv.ui.theme.Palette

@Composable
fun WelcomeScreen(onAdd: () -> Unit) {
    Box(Modifier.fillMaxSize().background(Palette.Background)) {
        EmptyState(R.drawable.ic_live_tv, stringResource(R.string.welcome_title), stringResource(R.string.welcome_body), action = stringResource(R.string.welcome_action), onAction = onAdd)
    }
}
