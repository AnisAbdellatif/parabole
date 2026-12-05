package app.parabole.tv.ui.nav

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.tv.material3.DrawerValue
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.Icon
import androidx.tv.material3.ModalNavigationDrawer
import androidx.tv.material3.NavigationDrawerItem
import androidx.tv.material3.NavigationDrawerItemDefaults
import androidx.tv.material3.Text
import androidx.tv.material3.rememberDrawerState
import app.parabole.shared.Destination
import app.parabole.shared.backTarget
import app.parabole.tv.AppContainer
import app.parabole.tv.R
import app.parabole.tv.ui.theme.Dimens
import app.parabole.tv.ui.theme.Palette
import kotlinx.coroutines.launch

private fun Destination.icon() = when (this) {
    Destination.HOME -> R.drawable.ic_home
    Destination.LIVE -> R.drawable.ic_live_tv
    Destination.GUIDE -> R.drawable.ic_guide
    Destination.SEARCH -> R.drawable.ic_search
    Destination.SETTINGS -> R.drawable.ic_settings
}

private fun Destination.label() = when (this) {
    Destination.HOME -> R.string.nav_home
    Destination.LIVE -> R.string.nav_live
    Destination.GUIDE -> R.string.nav_guide
    Destination.SEARCH -> R.string.nav_search
    Destination.SETTINGS -> R.string.nav_settings
}

/** Collapsed icon rail that opens over the content on focus; content keeps a rail-wide left inset. */
@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun MainScaffold(container: AppContainer, destination: Destination, onDestination: (Destination) -> Unit) {
    val drawer = rememberDrawerState(DrawerValue.Closed)
    val scope = rememberCoroutineScope()
    val open = drawer.currentValue == DrawerValue.Open
    val requesters = remember { Destination.entries.map { FocusRequester() } }
    LaunchedEffect(open) { if (open) runCatching { requesters[destination.ordinal].requestFocus() } }
    BackHandler(enabled = open) { scope.launch { drawer.setValue(DrawerValue.Closed) } }
    BackHandler(enabled = !open && backTarget(destination) != null) { backTarget(destination)?.let(onDestination) }

    ModalNavigationDrawer(
        drawerState = drawer,
        scrimBrush = Brush.horizontalGradient(listOf(Palette.Scrim, Color.Transparent)),
        drawerContent = { value ->
            Column(
                Modifier.fillMaxHeight().background(Brush.horizontalGradient(listOf(Palette.SurfaceLow, Palette.SurfaceLow.copy(alpha = if (value == DrawerValue.Open) 0.97f else 0.9f))))
                    .padding(horizontal = 12.dp, vertical = Dimens.SafeV).selectableGroup(),
                verticalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterVertically),
                horizontalAlignment = Alignment.Start,
            ) {
                Destination.entries.forEach { d ->
                    NavigationDrawerItem(
                        selected = d == destination,
                        modifier = Modifier.focusRequester(requesters[d.ordinal]),
                        onClick = {
                            onDestination(d)
                            scope.launch { drawer.setValue(DrawerValue.Closed) }
                        },
                        leadingContent = { Icon(painterResource(d.icon()), contentDescription = null, modifier = Modifier.size(28.dp)) },
                        colors = NavigationDrawerItemDefaults.colors(
                            selectedContainerColor = Palette.Accent.copy(alpha = 0.22f),
                            selectedContentColor = Color.White,
                            focusedContainerColor = Palette.FocusFill,
                            focusedContentColor = Palette.OnFocusFill,
                            focusedSelectedContainerColor = Palette.FocusFill,
                            focusedSelectedContentColor = Palette.OnFocusFill,
                        ),
                    ) { Text(stringResource(d.label()), style = androidx.tv.material3.MaterialTheme.typography.titleSmall, maxLines = 1) }
                }
            }
        },
    ) {
        Box(Modifier.fillMaxSize().background(Palette.Background).padding(start = Dimens.RailWidth)) {
            DestinationHost(container, destination)
        }
    }
}
