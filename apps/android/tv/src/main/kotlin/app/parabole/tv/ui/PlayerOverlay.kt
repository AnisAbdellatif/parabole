package app.parabole.tv.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.Text
import app.parabole.shared.PlayStatus
import app.parabole.shared.PlayerController
import app.parabole.shared.PlayerUiState
import kotlinx.coroutines.delay
import uniffi.parabole_ffi.StreamItem
import uniffi.parabole_ffi.TrackItem
import uniffi.parabole_ffi.TrackKindItem

private val Scrim = Color(0x99000000)

private fun clock(seconds: Double): String {
    val s = seconds.toLong().coerceAtLeast(0)
    return if (s >= 3600) "%d:%02d:%02d".format(s / 3600, s / 60 % 60, s % 60) else "%d:%02d".format(s / 60, s % 60)
}

/** [epg] is the channel row matching the playing title, when the Live list has it loaded. */
@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun PlayerOverlay(
    controller: PlayerController,
    ui: PlayerUiState,
    epg: StreamItem?,
    visible: Boolean,
    menu: Boolean,
    onMenu: (Boolean) -> Unit,
) {
    var toast by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(controller) {
        controller.driver.toasts.collect { text ->
            toast = text
            delay(3_000)
            if (toast == text) toast = null
        }
    }

    Box(Modifier.fillMaxSize().padding(SafeArea)) {
        if (ui.status == PlayStatus.REQUESTING) Text("Loading…", Modifier.align(Alignment.Center), style = MaterialTheme.typography.titleLarge)
        if (ui.status == PlayStatus.FAILED) Notice(ui.error ?: "Playback failed", "Press Back to return", Modifier.align(Alignment.Center))
        ui.gaveUp?.let { Notice("Playback failed: $it", "Press OK to retry, Back to leave", Modifier.align(Alignment.Center)) }
        ui.autoNext?.let { Notice("Next: ${it.title} in ${it.seconds}s", "OK plays now, Back cancels", Modifier.align(Alignment.Center)) }
        ui.zapDigits?.let { Notice(it, ui.zapTitle ?: "Press OK to go", Modifier.align(Alignment.TopEnd)) }
        toast?.let { Text(it, Modifier.align(Alignment.BottomCenter).background(Color(0xCC000000), RoundedCornerShape(8.dp)).padding(16.dp, 8.dp)) }

        if (visible || menu) {
            Column(Modifier.align(Alignment.TopStart).fillMaxWidth().background(Scrim, RoundedCornerShape(12.dp)).padding(20.dp)) {
                Row(horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text(ui.title, style = MaterialTheme.typography.titleLarge, maxLines = 1, modifier = Modifier.weight(1f, fill = false))
                    if (ui.isLive) Text("LIVE", Modifier.background(Accent, RoundedCornerShape(6.dp)).padding(10.dp, 2.dp))
                }
                val line = listOfNotNull(epg?.now?.let { "Now: $it" }, epg?.next?.let { "Next: $it" }).joinToString("   ")
                if (ui.isLive && line.isNotEmpty()) Text(line, color = Muted, maxLines = 1)
            }
            Column(Modifier.align(Alignment.BottomStart).fillMaxWidth().background(Scrim, RoundedCornerShape(12.dp)).padding(20.dp)) {
                if (!ui.isLive) ui.durationS?.let { Text("${clock(ui.positionS)} / ${clock(it)}") }
                TrackMenu(controller, ui.tracks, menu, onMenu)
            }
        }
    }
}

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
private fun Notice(title: String, hint: String, modifier: Modifier) {
    Column(modifier.background(Color(0xCC000000), RoundedCornerShape(12.dp)).padding(24.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        Text(title, style = MaterialTheme.typography.titleLarge)
        Text(hint, color = Muted)
    }
}

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
private fun TrackMenu(controller: PlayerController, tracks: List<TrackItem>, open: Boolean, onMenu: (Boolean) -> Unit) {
    val audio = tracks.filter { it.kind == TrackKindItem.AUDIO }
    val subs = tracks.filter { it.kind == TrackKindItem.SUB }
    if (!open) {
        if (audio.size > 1 || subs.isNotEmpty()) FocusSurface(onClick = { onMenu(true) }) { Label("Audio & subtitles") }
        return
    }
    fun label(t: TrackItem) = (if (t.selected) "✓ " else "") + listOfNotNull(t.title, t.lang).joinToString(" · ").ifEmpty { "Track ${t.id}" }
    Row(horizontalArrangement = Arrangement.spacedBy(24.dp)) {
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Text("Audio", color = Muted)
            audio.forEach { t -> FocusSurface(onClick = { controller.selectTrack(TrackKindItem.AUDIO, t.id) }) { Label(label(t)) } }
        }
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Text("Subtitles", color = Muted)
            FocusSurface(onClick = { controller.selectTrack(TrackKindItem.SUB, null) }) { Label(if (subs.none { it.selected }) "✓ Off" else "Off") }
            subs.forEach { t -> FocusSurface(onClick = { controller.selectTrack(TrackKindItem.SUB, t.id) }) { Label(label(t)) } }
        }
    }
}
