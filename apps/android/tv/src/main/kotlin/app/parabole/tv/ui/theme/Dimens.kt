package app.parabole.tv.ui.theme

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.ui.unit.dp

/** 960x540dp TV screen: 5% safe margins. */
object Dimens {
    val SafeH = 48.dp
    val SafeV = 27.dp
    val Safe = PaddingValues(horizontal = SafeH, vertical = SafeV)
    val RailWidth = 72.dp
    val DrawerWidth = 260.dp
    val CardRadius = 14.dp
    val RowRadius = 12.dp
    val FocusBorder = 3.dp
    const val FocusScale = 1.06f
    const val RowFocusScale = 1.02f
    val Gap = 16.dp
    val GapSmall = 8.dp
    val GapLarge = 32.dp
}
