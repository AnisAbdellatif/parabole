package app.parabole.tv.ui.components

import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import app.parabole.tv.ui.theme.Dimens
import app.parabole.tv.ui.theme.Palette

/** Pulsing placeholder rows shown while a list loads. */
@Composable
fun SkeletonRows(count: Int = 6, rowHeight: Dp = 76.dp, modifier: Modifier = Modifier) {
    val pulse by rememberInfiniteTransition(label = "skeleton").animateFloat(
        initialValue = 0.35f, targetValue = 0.8f,
        animationSpec = infiniteRepeatable(tween(800), RepeatMode.Reverse), label = "alpha",
    )
    Column(modifier, verticalArrangement = Arrangement.spacedBy(Dimens.GapSmall)) {
        repeat(count) {
            androidx.compose.foundation.layout.Box(
                Modifier.fillMaxWidth().height(rowHeight).alpha(pulse).background(Palette.Surface, RoundedCornerShape(Dimens.RowRadius)),
            )
        }
    }
}
