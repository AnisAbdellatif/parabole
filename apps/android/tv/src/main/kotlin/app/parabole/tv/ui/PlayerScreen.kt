package app.parabole.tv.ui

import android.view.KeyEvent
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.focusable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.nativeKeyCode
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.type
import androidx.compose.ui.viewinterop.AndroidView
import androidx.media3.ui.PlayerView
import app.parabole.shared.PlayStatus
import app.parabole.shared.PlayerController
import app.parabole.tv.AppContainer
import kotlinx.coroutines.delay

private const val SEEK_MS = 10_000L
private const val OVERLAY_MS = 5_000L

@Composable
fun PlayerScreen(container: AppContainer, controller: PlayerController) {
    val ui by controller.driver.ui.collectAsState()
    val keepOn by controller.driver.keepScreenOn.collectAsState()
    val live by container.live.state.collectAsState()
    var overlay by remember { mutableStateOf(true) }
    var shownAt by remember { mutableLongStateOf(System.nanoTime()) }
    var menu by remember { mutableStateOf(false) }
    val root = remember { FocusRequester() }

    fun show() { overlay = true; shownAt = System.nanoTime() }

    LaunchedEffect(menu) { if (!menu) root.tryRequest() }
    LaunchedEffect(overlay, shownAt, menu) {
        if (overlay && !menu) {
            delay(OVERLAY_MS)
            overlay = false
        }
    }
    LaunchedEffect(ui.status) { if (ui.status == PlayStatus.ENDED) container.closePlayer() }
    BackHandler {
        when {
            menu -> menu = false
            ui.autoNext != null -> controller.driver.confirmAutoNext(false)
            overlay && ui.status != PlayStatus.FAILED -> overlay = false
            else -> container.closePlayer()
        }
    }

    Box(
        Modifier.fillMaxSize().background(Color.Black).focusRequester(root).focusable().onPreviewKeyEvent { e ->
            e.type == KeyEventType.KeyDown && !menu &&
                handleKey(e.key.nativeKeyCode, controller, ui.isLive, overlay, ::show) { if (overlay) overlay = false else show() }
        },
    ) {
        AndroidView(
            factory = { ctx -> PlayerView(ctx).apply { useController = false; player = controller.player } },
            update = { it.keepScreenOn = keepOn },
            modifier = Modifier.fillMaxSize(),
        )
        PlayerOverlay(controller, ui, live.channels.firstOrNull { it.name == ui.title }, overlay, menu, onMenu = { menu = it; show() })
    }
}

/** Remote keys while the player has focus; true when the key was consumed. */
private fun handleKey(
    code: Int,
    c: PlayerController,
    live: Boolean,
    overlayVisible: Boolean,
    show: () -> Unit,
    toggleOverlay: () -> Unit,
): Boolean {
    val d = c.driver
    return when (code) {
        in KeyEvent.KEYCODE_0..KeyEvent.KEYCODE_9 -> { d.zapDigit(code - KeyEvent.KEYCODE_0); show(); true }
        in KeyEvent.KEYCODE_NUMPAD_0..KeyEvent.KEYCODE_NUMPAD_9 -> { d.zapDigit(code - KeyEvent.KEYCODE_NUMPAD_0); show(); true }
        KeyEvent.KEYCODE_CHANNEL_UP -> { d.channelStep(1); show(); true }
        KeyEvent.KEYCODE_CHANNEL_DOWN -> { d.channelStep(-1); show(); true }
        KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE, KeyEvent.KEYCODE_MEDIA_PLAY, KeyEvent.KEYCODE_MEDIA_PAUSE -> { c.togglePause(); show(); true }
        KeyEvent.KEYCODE_DPAD_UP -> { if (live) d.channelStep(1); show(); true }
        KeyEvent.KEYCODE_DPAD_DOWN -> { if (live) d.channelStep(-1); show(); true }
        KeyEvent.KEYCODE_DPAD_LEFT -> { if (!live) c.seekBy(-SEEK_MS); show(); true }
        KeyEvent.KEYCODE_DPAD_RIGHT -> { if (!live) c.seekBy(SEEK_MS); show(); true }
        KeyEvent.KEYCODE_DPAD_CENTER, KeyEvent.KEYCODE_ENTER -> {
            val ui = d.ui.value
            when {
                ui.zapDigits != null -> d.zapCommit()
                ui.gaveUp != null -> d.retry()
                ui.autoNext != null -> d.confirmAutoNext(true)
                live -> toggleOverlay()
                else -> { c.togglePause(); if (!overlayVisible) show() }
            }
            true
        }
        else -> false
    }
}
