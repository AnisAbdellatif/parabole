package app.parabole.tv.ui.components

import androidx.annotation.DrawableRes
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.dp
import androidx.tv.material3.Border
import androidx.tv.material3.Button
import androidx.tv.material3.ButtonDefaults
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.Icon
import androidx.tv.material3.Text
import app.parabole.tv.ui.theme.Dimens
import app.parabole.tv.ui.theme.Palette

/** tv-material Button in the app colours; [primary] is the filled accent call to action. */
@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun PButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    @DrawableRes icon: Int? = null,
    primary: Boolean = false,
    enabled: Boolean = true,
    large: Boolean = false,
) {
    Button(
        onClick = onClick,
        modifier = if (enabled) modifier else modifier.focusProperties { canFocus = false },
        enabled = enabled,
        shape = ButtonDefaults.shape(RoundedCornerShape(if (large) 16.dp else 12.dp)),
        scale = ButtonDefaults.scale(focusedScale = Dimens.FocusScale),
        border = ButtonDefaults.border(focusedBorder = Border(BorderStroke(Dimens.FocusBorder, Palette.AccentFocus))),
        contentPadding = if (large) PaddingValues(horizontal = 36.dp, vertical = 18.dp) else PaddingValues(horizontal = 22.dp, vertical = 12.dp),
        colors = ButtonDefaults.colors(
            containerColor = if (primary) Palette.Accent else Palette.SurfaceHigh,
            contentColor = if (primary) Palette.OnAccent else Color.White,
            focusedContainerColor = if (primary) Palette.AccentFocus else Palette.FocusFill,
            focusedContentColor = Palette.OnFocusFill,
            disabledContainerColor = Palette.Surface,
            disabledContentColor = Palette.Muted,
        ),
    ) {
        if (icon != null) {
            Icon(painterResource(icon), contentDescription = null, modifier = Modifier.size(24.dp))
            Spacer(Modifier.width(8.dp))
        }
        Text(text, style = if (large) androidx.tv.material3.MaterialTheme.typography.titleMedium else androidx.tv.material3.MaterialTheme.typography.labelLarge)
    }
}
