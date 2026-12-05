package app.parabole.tv.ui.components

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.Dp
import androidx.tv.material3.Border
import androidx.tv.material3.ClickableSurfaceDefaults
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.Surface
import app.parabole.tv.ui.theme.Dimens
import app.parabole.tv.ui.theme.Palette

/** requestFocus throws when the target is not composed yet; callers retry on the next state change. */
fun FocusRequester.tryRequest(): Boolean = runCatching { requestFocus() }.isSuccess

/** The one focusable panel look: tonal when idle, light fill + accent ring + scale when focused. */
@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun FocusSurface(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    selected: Boolean = false,
    radius: Dp = Dimens.RowRadius,
    scale: Float = Dimens.RowFocusScale,
    onLongClick: (() -> Unit)? = null,
    content: @Composable BoxScope.() -> Unit,
) {
    Surface(
        onClick = onClick,
        onLongClick = onLongClick,
        modifier = modifier,
        shape = ClickableSurfaceDefaults.shape(RoundedCornerShape(radius)),
        colors = ClickableSurfaceDefaults.colors(
            containerColor = if (selected) Palette.Accent.copy(alpha = 0.22f) else Palette.Surface,
            contentColor = Color.White,
            focusedContainerColor = Palette.FocusFill,
            focusedContentColor = Palette.OnFocusFill,
        ),
        border = ClickableSurfaceDefaults.border(focusedBorder = Border(BorderStroke(Dimens.FocusBorder, Palette.Accent), shape = RoundedCornerShape(radius))),
        scale = ClickableSurfaceDefaults.scale(focusedScale = scale),
        content = content,
    )
}
