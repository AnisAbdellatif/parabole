package app.parabole.tv.ui

import android.view.KeyEvent
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.nativeKeyCode
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.unit.dp
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.Text
import coil3.compose.AsyncImage
import uniffi.parabole_ffi.StreamItem

/** Coil would also load file:/content: URIs; playlists are untrusted, so only http(s) logos get through. */
fun safeLogo(url: String?): String? = url?.takeIf { it.startsWith("http://", true) || it.startsWith("https://", true) }

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun ChannelRow(
    channel: StreamItem,
    now: String?,
    next: String?,
    onPlay: () -> Unit,
    onFavorite: () -> Unit,
    modifier: Modifier = Modifier,
) {
    FocusSurface(
        onClick = onPlay,
        onLongClick = onFavorite,
        modifier = modifier.fillMaxWidth().onPreviewKeyEvent { e ->
            val menu = e.key.nativeKeyCode == KeyEvent.KEYCODE_MENU
            if (menu && e.type == KeyEventType.KeyUp) onFavorite()
            menu
        },
    ) {
        Row(Modifier.padding(12.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            Box(Modifier.size(64.dp)) {
                safeLogo(channel.logoUrl)?.let { AsyncImage(it, contentDescription = null, contentScale = ContentScale.Fit, modifier = Modifier.size(64.dp)) }
            }
            Column(Modifier.weight(1f)) {
                Text(channel.name, style = MaterialTheme.typography.titleMedium, maxLines = 1)
                val epg = listOfNotNull(now?.let { "Now: $it" }, next?.let { "Next: $it" }).joinToString("   ")
                if (epg.isNotEmpty()) Text(epg, maxLines = 1)
            }
            if (channel.favorite) Text("★")
        }
    }
}
