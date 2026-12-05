package app.parabole.tv.ui

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.runtime.CompositionLocalProvider
import androidx.tv.material3.LocalContentColor
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.runtime.Composable
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.Typography
import androidx.tv.material3.darkColorScheme

val Accent = Color(0xFFFF6A3D)
val Panel = Color(0xFF1B232C)
val PanelFocused = Color(0xFFE8EDF2)
val Muted = Color(0xFFA9B4BF)

/** 5% safe margins of a 960x540dp TV screen. */
val SafeArea = PaddingValues(horizontal = 48.dp, vertical = 27.dp)

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun ParaboleTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = darkColorScheme(
            primary = Accent,
            background = Color(0xFF0B1015),
            surface = Panel,
            onSurface = Color.White,
            onBackground = Color.White,
        ),
        typography = Typography(
            headlineMedium = TextStyle(fontSize = 40.sp),
            titleLarge = TextStyle(fontSize = 34.sp),
            titleMedium = TextStyle(fontSize = 28.sp),
            bodyLarge = TextStyle(fontSize = 28.sp),
            bodyMedium = TextStyle(fontSize = 24.sp),
            bodySmall = TextStyle(fontSize = 24.sp),
            labelLarge = TextStyle(fontSize = 24.sp),
            labelMedium = TextStyle(fontSize = 24.sp),
        ),
        content = { CompositionLocalProvider(LocalContentColor provides Color.White, content = content) },
    )
}
