package app.parabole.tv.ui

import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.unit.dp
import androidx.tv.material3.Text
import app.parabole.tv.ui.theme.Dimens
import app.parabole.tv.ui.theme.Palette

val Accent = Palette.Accent
val Muted = Palette.Muted
val SafeArea = Dimens.Safe

fun FocusRequester.tryRequest(): Boolean = runCatching { requestFocus() }.isSuccess

@Composable
fun Label(text: String) = Text(text, Modifier.padding(horizontal = 22.dp, vertical = 10.dp))

@Composable
fun FocusSurface(onClick: () -> Unit, modifier: Modifier = Modifier, content: @Composable BoxScope.() -> Unit) =
    app.parabole.tv.ui.components.FocusSurface(onClick, modifier, content = content)
