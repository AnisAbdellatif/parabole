package app.parabole.tv.ui.theme

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.LocalContentColor
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.Typography
import androidx.tv.material3.darkColorScheme

/** Brand coral on cool charcoal tonal surfaces. Contrast: Muted on Background 8:1, Accent on Background 7:1. */
object Palette {
    val Background = Color(0xFF0E1318)
    val SurfaceLow = Color(0xFF151C23)
    val Surface = Color(0xFF1C252E)
    val SurfaceHigh = Color(0xFF26323D)
    val Accent = Color(0xFFFF7A4D)
    val OnAccent = Color(0xFF1A0A04)
    val AccentFocus = Color(0xFFFFC2A8)
    val FocusFill = Color(0xFFE9EEF3)
    val OnFocusFill = Color(0xFF0E1318)
    val Muted = Color(0xFFA9B4BF)
    val Scrim = Color(0xCC05080B)
    val Ok = Color(0xFF58D68D)
    val Error = Color(0xFFFF6B6B)
}

@OptIn(ExperimentalTvMaterial3Api::class)
private val AppTypography = Typography(
    displaySmall = TextStyle(fontSize = 44.sp, fontWeight = FontWeight.Bold),
    headlineLarge = TextStyle(fontSize = 38.sp, fontWeight = FontWeight.Bold),
    headlineMedium = TextStyle(fontSize = 32.sp, fontWeight = FontWeight.SemiBold),
    headlineSmall = TextStyle(fontSize = 26.sp, fontWeight = FontWeight.SemiBold),
    titleLarge = TextStyle(fontSize = 28.sp, fontWeight = FontWeight.SemiBold),
    titleMedium = TextStyle(fontSize = 22.sp, fontWeight = FontWeight.Medium),
    titleSmall = TextStyle(fontSize = 18.sp, fontWeight = FontWeight.Medium),
    bodyLarge = TextStyle(fontSize = 22.sp),
    bodyMedium = TextStyle(fontSize = 20.sp),
    bodySmall = TextStyle(fontSize = 16.sp),
    labelLarge = TextStyle(fontSize = 20.sp, fontWeight = FontWeight.Medium),
    labelMedium = TextStyle(fontSize = 16.sp, fontWeight = FontWeight.Medium),
    labelSmall = TextStyle(fontSize = 16.sp),
)

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun ParaboleTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = darkColorScheme(
            primary = Palette.Accent,
            onPrimary = Palette.OnAccent,
            primaryContainer = Palette.SurfaceHigh,
            onPrimaryContainer = Color.White,
            secondary = Palette.AccentFocus,
            background = Palette.Background,
            onBackground = Color.White,
            surface = Palette.Surface,
            onSurface = Color.White,
            surfaceVariant = Palette.SurfaceHigh,
            onSurfaceVariant = Palette.Muted,
            border = Palette.Muted,
            borderVariant = Palette.SurfaceHigh,
            error = Palette.Error,
            scrim = Palette.Scrim,
        ),
        typography = AppTypography,
        content = { CompositionLocalProvider(LocalContentColor provides Color.White, content = content) },
    )
}
