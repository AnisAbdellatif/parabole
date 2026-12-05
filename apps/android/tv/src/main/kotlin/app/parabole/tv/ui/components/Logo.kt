package app.parabole.tv.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.Text
import coil3.compose.AsyncImage
import coil3.request.ImageRequest
import coil3.size.Size
import app.parabole.shared.initialsOf
import app.parabole.shared.isHttpUrl

private val Tints = listOf(0xFF3D5A80, 0xFF6A4C93, 0xFF2A7F62, 0xFF9C4A3C, 0xFF7A6A2F, 0xFF3A6EA5, 0xFF8A3F6B).map(::Color)

/** Channel/poster tile: Coil image for http(s) URLs, initials on a tinted tile when missing or failed. */
@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun ChannelLogo(name: String, url: String?, modifier: Modifier = Modifier, width: Dp = 56.dp, height: Dp = width, radius: Dp = 8.dp) {
    val usable = url?.takeIf { isHttpUrl(it) }
    var loaded by remember(usable) { mutableStateOf(false) }
    val density = androidx.compose.ui.platform.LocalDensity.current
    val px = with(density) { Size(width.roundToPx(), height.roundToPx()) }
    val tint = Tints[(name.hashCode() and 0x7fffffff) % Tints.size]
    Box(
        modifier.size(width, height).background(if (loaded) Color(0xFF10161C) else tint, RoundedCornerShape(radius)).clearAndSetSemantics { },
        contentAlignment = Alignment.Center,
    ) {
        if (!loaded) Text(initialsOf(name), fontSize = (height.value * 0.38f).sp, color = Color.White)
        if (usable != null) {
            AsyncImage(
                model = ImageRequest.Builder(LocalContext.current).data(usable).size(px).build(),
                contentDescription = null,
                contentScale = ContentScale.Fit,
                onSuccess = { loaded = true },
                modifier = Modifier.size(width, height),
            )
        }
    }
}
