package app.parabole.tv.ui.home

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.tv.material3.Border
import androidx.tv.material3.Card
import androidx.tv.material3.CardDefaults
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.Text
import app.parabole.tv.R
import app.parabole.tv.ui.components.ChannelLogo
import app.parabole.tv.ui.components.ThinProgress
import app.parabole.tv.ui.theme.Dimens
import app.parabole.tv.ui.theme.Palette
import uniffi.parabole_ffi.MediaKind
import uniffi.parabole_ffi.StreamItem

val CardWidth = 232.dp

/** One-line subtitle under a card: now playing for live, percent watched for VOD. */
@Composable
fun subtitleOf(item: StreamItem): String = when {
    item.media == MediaKind.LIVE -> item.now ?: stringResource(R.string.home_live_now)
    item.progress != null -> stringResource(R.string.home_watched, (item.progress!! * 100).toInt())
    else -> ""
}

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun ShelfCard(item: StreamItem, onClick: () -> Unit, onFocus: (StreamItem) -> Unit, modifier: Modifier = Modifier) {
    val desc = stringResource(R.string.home_play_desc, item.name)
    Card(
        onClick = onClick,
        modifier = modifier.width(CardWidth).onFocusChanged { if (it.isFocused) onFocus(item) }.semantics { contentDescription = desc },
        shape = CardDefaults.shape(RoundedCornerShape(Dimens.CardRadius)),
        scale = CardDefaults.scale(focusedScale = Dimens.FocusScale),
        border = CardDefaults.border(focusedBorder = Border(BorderStroke(Dimens.FocusBorder, Palette.Accent), shape = RoundedCornerShape(Dimens.CardRadius))),
        colors = CardDefaults.colors(containerColor = Palette.Surface, focusedContainerColor = Palette.SurfaceHigh),
    ) {
        Box(Modifier.fillMaxWidth().background(Palette.SurfaceLow), contentAlignment = Alignment.Center) {
            Box(Modifier.padding(vertical = 18.dp)) { ChannelLogo(item.name, item.logoUrl, width = 96.dp, height = 96.dp, radius = 12.dp) }
            item.progress?.let { ThinProgress(it, Modifier.align(Alignment.BottomCenter).padding(horizontal = 12.dp, vertical = 8.dp)) }
        }
        Column(Modifier.padding(horizontal = 14.dp, vertical = 10.dp)) {
            Text(item.name, style = MaterialTheme.typography.titleSmall, color = androidx.compose.ui.graphics.Color.White, maxLines = 1)
            Text(subtitleOf(item), style = MaterialTheme.typography.bodySmall, color = Palette.Muted, maxLines = 1)
        }
    }
}
