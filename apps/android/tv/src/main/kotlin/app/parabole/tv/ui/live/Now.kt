package app.parabole.tv.ui.live

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import kotlinx.coroutines.delay

/** Wall-clock seconds, refreshed every 30 s so progress bars creep forward without per-second recomposition. */
@Composable
fun rememberNowSeconds(): Long {
    val state = remember { mutableLongStateOf(System.currentTimeMillis() / 1000) }
    LaunchedEffect(Unit) {
        while (true) {
            delay(30_000)
            state.longValue = System.currentTimeMillis() / 1000
        }
    }
    return state.longValue
}
