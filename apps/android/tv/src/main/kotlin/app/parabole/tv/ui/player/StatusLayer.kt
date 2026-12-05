package app.parabole.tv.ui.player

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.Icon
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.Text
import app.parabole.shared.PlayStatus
import app.parabole.shared.friendlyError
import app.parabole.shared.PlayerController
import app.parabole.shared.PlayerUiState
import app.parabole.tv.R
import app.parabole.tv.ui.components.PButton
import app.parabole.tv.ui.components.Spinner
import app.parabole.tv.ui.components.secondaryColor
import app.parabole.tv.ui.components.tryRequest
import app.parabole.tv.ui.theme.Dimens
import app.parabole.tv.ui.theme.Palette
import kotlinx.coroutines.delay

private const val SPINNER_DELAY_MS = 400L
private const val TOAST_MS = 3_000L

/** Spinner after a short grace period so quick stalls and instant zaps do not flash it. */
@Composable
fun BufferingSpinner(controller: PlayerController, requesting: Boolean, modifier: Modifier = Modifier) {
    val buffering by controller.buffering.collectAsState()
    var show by remember { mutableStateOf(false) }
    val wanted = buffering || requesting
    LaunchedEffect(wanted) {
        if (wanted) {
            delay(SPINNER_DELAY_MS)
            show = true
        } else {
            show = false
        }
    }
    if (show) Box(modifier.fillMaxSize(), contentAlignment = Alignment.Center) { Spinner() }
}

/** Plain-language failure with the two ways out; Retry takes focus. */
@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun PlayerError(reason: String, onRetry: () -> Unit, onLeave: () -> Unit, modifier: Modifier = Modifier, onTryAnother: (() -> Unit)? = null) {
    val retry = remember { FocusRequester() }
    LaunchedEffect(Unit) { retry.tryRequest() }
    Box(modifier.fillMaxSize().background(Palette.Scrim), contentAlignment = Alignment.Center) {
        Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(14.dp), modifier = Modifier.padding(Dimens.GapLarge)) {
            Icon(painterResource(R.drawable.ic_warning), null, Modifier.size(56.dp), tint = Palette.Error)
            Text(stringResource(R.string.player_failed_title), style = MaterialTheme.typography.headlineMedium)
            Text(reason, style = MaterialTheme.typography.bodyLarge, color = secondaryColor(), textAlign = TextAlign.Center)
            Row(horizontalArrangement = Arrangement.spacedBy(Dimens.Gap), modifier = Modifier.padding(top = 10.dp)) {
                PButton(stringResource(R.string.player_retry), onRetry, Modifier.focusRequester(retry), icon = R.drawable.ic_refresh, primary = true)
                onTryAnother?.let { PButton(stringResource(R.string.player_try_another), it, icon = R.drawable.ic_settings) }
                PButton(stringResource(R.string.player_leave), onLeave)
            }
        }
    }
}

/** Digits typed with the remote, shown top right until the jump happens. */
@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun ZapBanner(digits: String, title: String?, modifier: Modifier = Modifier) {
    Column(modifier.background(Palette.Scrim, RoundedCornerShape(Dimens.CardRadius)).padding(horizontal = 28.dp, vertical = 18.dp), horizontalAlignment = Alignment.End) {
        Text(digits, style = MaterialTheme.typography.displaySmall, color = Palette.AccentFocus)
        Text(title ?: stringResource(R.string.player_zap_hint), style = MaterialTheme.typography.titleMedium, maxLines = 1)
    }
}

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun AutoNextBanner(title: String, seconds: Int, modifier: Modifier = Modifier) {
    Column(modifier.background(Palette.Scrim, RoundedCornerShape(Dimens.CardRadius)).padding(24.dp)) {
        Text(stringResource(R.string.player_next_title, title), style = MaterialTheme.typography.titleLarge, maxLines = 1)
        Text(stringResource(R.string.player_next_hint, seconds), style = MaterialTheme.typography.bodyMedium, color = secondaryColor())
    }
}

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun ToastLayer(controller: PlayerController, modifier: Modifier = Modifier) {
    var toast by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(controller) {
        controller.driver.toasts.collect { text ->
            toast = text
            delay(TOAST_MS)
            if (toast == text) toast = null
        }
    }
    toast?.let { Text(it, modifier.background(Palette.Scrim, RoundedCornerShape(10.dp)).padding(horizontal = 20.dp, vertical = 10.dp), style = MaterialTheme.typography.bodyLarge) }
}

fun PlayerUiState.failure(): String? = if (status == PlayStatus.FAILED) error ?: friendlyError(null) else gaveUp
