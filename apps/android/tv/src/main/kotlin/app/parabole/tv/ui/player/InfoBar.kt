package app.parabole.tv.ui.player

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.Text
import app.parabole.shared.EpgSlot
import app.parabole.shared.PlayerController
import app.parabole.shared.PlayerUiState
import app.parabole.shared.clockLocal
import app.parabole.shared.durationText
import app.parabole.shared.timeRange
import app.parabole.tv.R
import app.parabole.tv.ui.components.ChannelLogo
import app.parabole.tv.ui.components.Chip
import app.parabole.tv.ui.components.ThinProgress
import app.parabole.tv.ui.components.secondaryColor
import app.parabole.tv.ui.live.rememberNowSeconds
import app.parabole.tv.ui.theme.Dimens
import app.parabole.tv.ui.theme.Palette
import uniffi.parabole_ffi.StreamItem

private val BottomScrim = Brush.verticalGradient(0f to Color.Transparent, 0.4f to Color(0xC005080B), 1f to Color(0xF205080B))

/** Bottom banner: channel identity, now/next with progress, quality badge and wall clock (live) or the seek bar (VOD). */
@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun InfoBar(controller: PlayerController, ui: PlayerUiState, item: StreamItem?, number: Long?, slot: EpgSlot?, modifier: Modifier = Modifier) {
    val nowS = rememberNowSeconds()
    val quality by controller.quality.collectAsState()
    Column(modifier.fillMaxWidth().background(BottomScrim).padding(horizontal = Dimens.SafeH, vertical = Dimens.SafeV).padding(top = 64.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            if (item != null) {
                ChannelLogo(item.name, item.logoUrl, width = 96.dp, height = 64.dp)
                Spacer(Modifier.width(20.dp))
            }
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                    number?.let { Text(it.toString(), style = MaterialTheme.typography.headlineSmall, color = Palette.AccentFocus) }
                    Text(ui.title, style = MaterialTheme.typography.headlineSmall, maxLines = 1, modifier = Modifier.weight(1f, fill = false))
                    if (ui.isLive) Chip(stringResource(R.string.live_badge), container = Palette.Accent, content = Palette.OnAccent)
                    quality?.let { Chip(it) }
                }
                if (ui.isLive) NowNext(slot, nowS) else SeekBar(controller)
            }
            if (ui.isLive) Text(clockLocal(nowS), style = MaterialTheme.typography.headlineSmall, modifier = Modifier.padding(start = 20.dp))
        }
    }
}

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
private fun NowNext(slot: EpgSlot?, nowS: Long) {
    if (slot?.nowTitle == null) {
        Text(stringResource(R.string.player_no_guide), style = MaterialTheme.typography.bodyLarge, color = secondaryColor())
        return
    }
    Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Text(slot.nowTitle!!, style = MaterialTheme.typography.titleMedium, maxLines = 1, modifier = Modifier.weight(1f, fill = false))
        timeRange(slot.nowStart, slot.nowEnd)?.let { Text(it, style = MaterialTheme.typography.titleMedium, color = secondaryColor(), maxLines = 1) }
    }
    slot.progress(nowS)?.let { ThinProgress(it, Modifier.fillMaxWidth(), height = 6.dp) }
    slot.nextTitle?.let { Text(stringResource(R.string.live_next_at, it), style = MaterialTheme.typography.bodyLarge, color = secondaryColor(), maxLines = 1) }
}

/** Reads the playback clock itself so only this bar redraws each second. */
@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun SeekBar(controller: PlayerController, modifier: Modifier = Modifier) {
    val p by controller.driver.progress.collectAsState()
    val total = p.durationS
    Row(modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
        Text(durationText(p.positionS), style = MaterialTheme.typography.titleMedium)
        ThinProgress(if (total != null && total > 0) (p.positionS / total).toFloat().coerceIn(0f, 1f) else 0f, Modifier.weight(1f), height = 8.dp)
        Text(total?.let { durationText(it) } ?: "--:--", style = MaterialTheme.typography.titleMedium, color = secondaryColor())
    }
}
