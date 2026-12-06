package app.parabole.tv.ui.live

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.Icon
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.Text
import app.parabole.shared.EpgSlot
import app.parabole.shared.clockLocal
import app.parabole.shared.timeRange
import app.parabole.tv.R
import app.parabole.tv.ui.components.ChannelLogo
import app.parabole.tv.ui.components.Chip
import app.parabole.tv.ui.components.FocusSurface
import app.parabole.tv.ui.components.ThinProgress
import app.parabole.tv.ui.components.secondaryColor
import app.parabole.tv.ui.theme.Palette
import uniffi.parabole_ffi.StreamItem

/** Rich TiviMate-style row: number, logo, name, now title + time, progress, next title, favourite, live marker. */
@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun ChannelRowItem(
    number: Long,
    item: StreamItem,
    slot: EpgSlot?,
    nowS: Long,
    playing: Boolean,
    onClick: () -> Unit,
    onLongClick: () -> Unit,
    onFocus: () -> Unit,
    modifier: Modifier = Modifier,
    compact: Boolean = false,
) {
    val favorite = stringResource(R.string.live_favorite_desc)
    val desc = buildString {
        append(item.name)
        slot?.nowTitle?.let { append(", ").append(it) }
        if (item.favorite) append(", ").append(favorite)
    }
    FocusSurface(
        onClick = onClick,
        onLongClick = onLongClick,
        selected = playing,
        modifier = modifier.fillMaxWidth().height(if (compact) 68.dp else 84.dp).onFocusChanged { if (it.isFocused) onFocus() }.semantics { contentDescription = desc },
    ) {
        Row(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(number.toString(), Modifier.width(52.dp), style = MaterialTheme.typography.titleSmall, color = secondaryColor(), textAlign = TextAlign.End, maxLines = 1)
            Spacer(Modifier.width(12.dp))
            ChannelLogo(item.name, item.logoUrl, width = if (compact) 64.dp else 72.dp, height = if (compact) 44.dp else 50.dp)
            Spacer(Modifier.width(14.dp))
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(item.name, style = MaterialTheme.typography.titleMedium, maxLines = 1, overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis)
                NowLine(slot, compact)
                if (!compact) ProgressLine(slot, nowS)
            }
            if (item.favorite) Icon(painterResource(R.drawable.ic_star), null, tint = Palette.Accent, modifier = Modifier.padding(start = 8.dp).size(22.dp))
            if (playing) Chip(stringResource(R.string.live_badge), Modifier.padding(start = 8.dp), container = Palette.Accent, content = Palette.OnAccent)
        }
    }
}

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
private fun NowLine(slot: EpgSlot?, compact: Boolean) {
    val title = slot?.nowTitle
    if (title == null) {
        Text(stringResource(R.string.live_no_guide), style = MaterialTheme.typography.bodySmall, color = secondaryColor(), maxLines = 1)
        return
    }
    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        Text(title, Modifier.weight(1f, fill = false), style = MaterialTheme.typography.bodySmall, maxLines = 1)
        if (!compact) timeRange(slot.nowStart, slot.nowEnd)?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = secondaryColor(), maxLines = 1) }
    }
}

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
private fun ProgressLine(slot: EpgSlot?, nowS: Long) {
    val progress = slot?.progress(nowS)
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        if (progress != null) ThinProgress(progress, Modifier.weight(0.4f))
        slot?.nextTitle?.let {
            Text(stringResource(R.string.live_next_at, it), Modifier.weight(0.6f), style = MaterialTheme.typography.bodySmall, color = secondaryColor(), maxLines = 1)
        }
    }
}

/** "15:00  Title" line for the detail pane. */
fun nextLine(slot: EpgSlot): String? = slot.nextTitle?.let { t -> slot.nextStart?.let { "${clockLocal(it)}  $t" } ?: t }
