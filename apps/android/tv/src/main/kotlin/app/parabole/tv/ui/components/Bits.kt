package app.parabole.tv.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.Text
import app.parabole.tv.ui.theme.Palette

/** Thin progress bar; [fraction] is clamped to 0..1. */
@Composable
fun ThinProgress(fraction: Float, modifier: Modifier = Modifier, height: Dp = 4.dp, track: Color = Color(0x33FFFFFF)) {
    Box(modifier.fillMaxWidth().height(height).background(track, RoundedCornerShape(height))) {
        Box(Modifier.fillMaxHeight().fillMaxWidth(fraction.coerceIn(0f, 1f)).background(Palette.Accent, RoundedCornerShape(height)))
    }
}

/** Small rounded label: status, quality, LIVE. */
@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun Chip(text: String, modifier: Modifier = Modifier, container: Color = Palette.SurfaceHigh, content: Color = Color.White) {
    Text(
        text,
        modifier.background(container, RoundedCornerShape(8.dp)).padding(horizontal = 10.dp, vertical = 3.dp),
        style = MaterialTheme.typography.labelMedium,
        color = content,
        maxLines = 1,
    )
}

/** Secondary text colour that stays readable on both the dark rows and the light focused fill. */
@Composable
fun secondaryColor(): Color = androidx.tv.material3.LocalContentColor.current.copy(alpha = 0.74f)
