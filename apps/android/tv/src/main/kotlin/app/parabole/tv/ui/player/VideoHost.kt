package app.parabole.tv.ui.player

import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.ui.Modifier
import androidx.compose.ui.viewinterop.AndroidView
import app.parabole.shared.PlayerEngine

/** The active engine's own video view (PlayerView, mpv SurfaceView or VLCVideoLayout); a new engine gets a fresh view. */
@Composable
fun VideoHost(engine: PlayerEngine, keepScreenOn: Boolean, modifier: Modifier = Modifier) {
    key(engine) {
        AndroidView(
            factory = { ctx -> engine.createVideoView(ctx) },
            update = { it.keepScreenOn = keepScreenOn },
            modifier = modifier,
        )
    }
}
