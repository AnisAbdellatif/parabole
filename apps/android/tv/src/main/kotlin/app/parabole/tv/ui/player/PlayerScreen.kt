package app.parabole.tv.ui.player

import android.view.KeyEvent
import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.slideOutVertically
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.focusable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.nativeKeyCode
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import app.parabole.shared.Overlay
import app.parabole.shared.PlayStatus
import app.parabole.shared.PlayerController
import app.parabole.shared.afterBack
import app.parabole.shared.nextSpeed
import app.parabole.tv.AppContainer
import app.parabole.tv.R
import app.parabole.tv.ui.components.tryRequest
import app.parabole.tv.ui.theme.Dimens
import kotlinx.coroutines.delay
import uniffi.parabole_ffi.TrackKindItem

private const val INFO_MS = 5_000L
private val Fade = tween<Float>(200)

/** Full-screen video with zero chrome until the remote asks for something; see [Overlay]. */
@Composable
fun PlayerScreen(container: AppContainer, controller: PlayerController) {
    val ui by controller.driver.ui.collectAsState()
    val keepOn by controller.driver.keepScreenOn.collectAsState()
    val engine by controller.engine.collectAsState()
    var overlay by remember { mutableStateOf(Overlay.INFO) }
    var shownAt by remember { mutableLongStateOf(0L) }
    var okFired by remember { mutableStateOf(false) }
    val root = remember { FocusRequester() }
    val failure = ui.failure()

    fun open(o: Overlay) { overlay = o; shownAt = System.nanoTime() }

    LaunchedEffect(overlay, failure) { if (failure == null && (overlay == Overlay.NONE || overlay == Overlay.INFO)) root.tryRequest() }
    LaunchedEffect(overlay, shownAt) { if (overlay == Overlay.INFO) { delay(INFO_MS); overlay = Overlay.NONE } }
    LaunchedEffect(ui.status) { if (ui.status == PlayStatus.ENDED) container.closePlayer() }
    LaunchedEffect(ui.streamId) { ui.streamId?.let { container.live.onVisible(listOf(it)) } }
    BackHandler {
        when {
            failure != null -> container.closePlayer()
            ui.autoNext != null -> controller.driver.confirmAutoNext(false)
            overlay != Overlay.NONE -> overlay = overlay.afterBack()
            else -> container.closePlayer()
        }
    }

    Box(
        Modifier.fillMaxSize().background(Color.Black).focusRequester(root).focusable().onPreviewKeyEvent { e ->
            if (failure != null || overlay.holdsFocus()) return@onPreviewKeyEvent false
            val code = e.key.nativeKeyCode
            if (code == KeyEvent.KEYCODE_DPAD_CENTER || code == KeyEvent.KEYCODE_ENTER) {
                okKey(e.type == KeyEventType.KeyDown, e.nativeKeyEvent.repeatCount, okFired, { okFired = it }, controller, ui.isLive, overlay, ::open) { overlay = it }
            } else e.type == KeyEventType.KeyDown && handleRemoteKey(code, controller, ui.isLive, ::open)
        },
    ) {
        engine?.let { VideoHost(it, keepOn, Modifier.fillMaxSize()) }
        BufferingSpinner(controller, requesting = ui.status == PlayStatus.REQUESTING && failure == null)
        ui.zapDigits?.let { ZapBanner(it, ui.zapTitle, Modifier.align(Alignment.TopEnd).padding(Dimens.Safe)) }
        ui.autoNext?.let { AutoNextBanner(it.title, it.seconds, Modifier.align(Alignment.BottomEnd).padding(Dimens.Safe)) }
        ToastLayer(controller, Modifier.align(Alignment.TopCenter).padding(top = Dimens.SafeV))
        Overlays(container, controller, overlay, ::open) { overlay = it }
        failure?.let {
            val retry = { if (ui.gaveUp != null) controller.driver.retry() else container.lastPlayId?.let(container::play); Unit }
            PlayerError(
                it,
                onRetry = retry,
                onLeave = container::closePlayer,
                onTryAnother = if (controller.availableEngines.size > 1) ({ controller.switchEngine(reopen = false); retry() }) else null,
            )
        }
    }
}

private fun Overlay.holdsFocus() = this == Overlay.PANEL || this == Overlay.QUICK || this == Overlay.AUDIO || this == Overlay.SUBTITLES

/** OK: short press toggles info (live) or pause (VOD), long press opens the quick bar; digits pending commit instead. */
private fun okKey(
    down: Boolean, repeat: Int, fired: Boolean, setFired: (Boolean) -> Unit,
    c: PlayerController, live: Boolean, overlay: Overlay, open: (Overlay) -> Unit, set: (Overlay) -> Unit,
): Boolean {
    if (down) {
        if (repeat == 0) setFired(false) else if (!fired) { setFired(true); open(Overlay.QUICK) }
        return true
    }
    if (fired) return true
    val d = c.driver
    val ui = d.ui.value
    when {
        ui.zapDigits != null -> d.zapCommit()
        ui.autoNext != null -> d.confirmAutoNext(true)
        live -> if (overlay == Overlay.INFO) set(Overlay.NONE) else open(Overlay.INFO)
        else -> { c.togglePause(); open(Overlay.INFO) }
    }
    return true
}

@Composable
private fun androidx.compose.foundation.layout.BoxScope.Overlays(container: AppContainer, controller: PlayerController, overlay: Overlay, open: (Overlay) -> Unit, set: (Overlay) -> Unit) {
    val ui by controller.driver.ui.collectAsState()
    val live by container.live.state.collectAsState()
    val speed by controller.speed.collectAsState()
    val engine by controller.engine.collectAsState()
    val item = live.channels.firstOrNull { it.id == ui.streamId }
    val number = live.channels.indexOfFirst { it.id == ui.streamId }.takeIf { it >= 0 }?.let(live::channelNumber)
    val bottom = Modifier.align(Alignment.BottomCenter)
    AnimatedVisibility(overlay == Overlay.INFO, bottom, enter = fadeIn(Fade) + slideInVertically(tween(200)) { it / 3 }, exit = fadeOut(Fade) + slideOutVertically(tween(150)) { it / 3 }) {
        InfoBar(controller, ui, item, number, ui.streamId?.let { live.epg[it] })
    }
    AnimatedVisibility(overlay == Overlay.PANEL, Modifier.align(Alignment.CenterStart), enter = fadeIn(Fade) + slideInHorizontally(tween(200)) { -it }, exit = fadeOut(Fade) + slideOutHorizontally(tween(150)) { -it }) {
        ChannelPanel(container.live, ui.streamId, onPick = { container.play(it); open(Overlay.INFO) })
    }
    val quick = overlay == Overlay.QUICK || overlay == Overlay.AUDIO || overlay == Overlay.SUBTITLES
    AnimatedVisibility(overlay == Overlay.QUICK, bottom, enter = fadeIn(Fade) + slideInVertically(tween(200)) { it / 3 }, exit = fadeOut(Fade) + slideOutVertically(tween(150)) { it / 3 }) {
        QuickBar(
            QuickActions(
                live = ui.isLive,
                hasAudio = ui.tracks.count { it.kind == TrackKindItem.AUDIO } > 1,
                hasSubs = ui.tracks.any { it.kind == TrackKindItem.SUB },
                favorite = item?.favorite == true, speed = speed,
                open = set, toggleFavorite = { ui.streamId?.let(container.live::toggleFavorite) },
                cycleSpeed = { controller.setSpeed(nextSpeed(speed)) }, restart = controller::restart,
                playerName = engine?.takeIf { controller.availableEngines.size > 1 }?.let { stringResource(engineLabel(it.id)) },
                switchPlayer = { controller.switchEngine() },
            ),
        )
    }
    if (quick && overlay != Overlay.QUICK) {
        val audio = overlay == Overlay.AUDIO
        val kind = if (audio) TrackKindItem.AUDIO else TrackKindItem.SUB
        val tracks = ui.tracks.filter { it.kind == kind }
        TrackPicker(
            stringResource(if (audio) R.string.player_audio else R.string.player_subtitles), tracks,
            offLabel = if (audio) null else stringResource(R.string.player_subtitles_off), noneSelected = tracks.none { it.selected },
            onPick = { controller.selectTrack(kind, it) }, modifier = Modifier.align(Alignment.BottomCenter).padding(bottom = Dimens.SafeV + 24.dp),
        )
    }
}
