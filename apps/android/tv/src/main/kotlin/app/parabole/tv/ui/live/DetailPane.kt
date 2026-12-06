package app.parabole.tv.ui.live

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.Text
import app.parabole.shared.EpgSlot
import app.parabole.shared.timeRange
import app.parabole.tv.R
import app.parabole.tv.ui.components.ChannelLogo
import app.parabole.tv.ui.components.Chip
import app.parabole.tv.ui.components.ThinProgress
import app.parabole.tv.ui.theme.Dimens
import app.parabole.tv.ui.theme.Palette
import uniffi.parabole_ffi.StreamItem

/** Larger logo plus now/next details for the focused channel. Also used as the expanded card in the player panel. */
@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun DetailPane(item: StreamItem?, number: Long?, slot: EpgSlot?, nowS: Long, playing: Boolean, modifier: Modifier = Modifier, showHint: Boolean = true) {
    Column(
        modifier.fillMaxHeight().background(Palette.SurfaceLow, RoundedCornerShape(Dimens.CardRadius)).padding(24.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        if (item == null) return@Column
        Row(horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically) {
            ChannelLogo(item.name, item.logoUrl, width = 104.dp, height = 72.dp, radius = 12.dp)
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(item.name, style = MaterialTheme.typography.titleLarge, maxLines = 2, overflow = TextOverflow.Ellipsis)
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    number?.let { Chip(stringResource(R.string.live_number, it)) }
                    if (playing) Chip(stringResource(R.string.live_badge), container = Palette.Accent, content = Palette.OnAccent)
                }
            }
        }
        val now = slot?.nowTitle
        if (now == null) {
            Text(stringResource(R.string.live_no_guide), style = MaterialTheme.typography.bodyLarge, color = Palette.Muted)
        } else {
            Text(stringResource(R.string.live_now), style = MaterialTheme.typography.labelMedium, color = Palette.Accent)
            Text(now, style = MaterialTheme.typography.titleMedium, maxLines = 2, overflow = TextOverflow.Ellipsis)
            timeRange(slot.nowStart, slot.nowEnd)?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = Palette.Muted) }
            slot.progress(nowS)?.let { ThinProgress(it, Modifier.fillMaxWidth(), height = 6.dp) }
            slot.description?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = Palette.Muted, maxLines = 5, overflow = TextOverflow.Ellipsis) }
            nextLine(slot)?.let {
                Text(stringResource(R.string.live_next), style = MaterialTheme.typography.labelMedium, color = Palette.Accent, modifier = Modifier.padding(top = 4.dp))
                Text(it, style = MaterialTheme.typography.bodyMedium, maxLines = 2, overflow = TextOverflow.Ellipsis)
            }
        }
        if (showHint) Text(stringResource(R.string.live_hint), style = MaterialTheme.typography.bodySmall, color = Palette.Muted, modifier = Modifier.padding(top = 8.dp))
    }
}
