package app.parabole.tv.ui.settings

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.OffsetMapping
import androidx.compose.ui.text.input.TransformedText
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.Surface
import androidx.tv.material3.Text
import app.parabole.shared.SourcesViewModel
import app.parabole.tv.R
import app.parabole.tv.ui.components.Chip
import app.parabole.tv.ui.components.PButton
import app.parabole.tv.ui.components.tryRequest
import app.parabole.tv.ui.theme.Dimens
import app.parabole.tv.ui.theme.Palette
import uniffi.parabole_ffi.SourceKindItem

/** Same length as the input (so offsets map 1:1): the value of `password=` shows as dots. */
private object HidePassword : VisualTransformation {
    private val pattern = Regex("(password=)([^&\\s]*)", RegexOption.IGNORE_CASE)

    override fun filter(text: AnnotatedString): TransformedText {
        val masked = pattern.replace(text.text) { it.groupValues[1] + "•".repeat(it.groupValues[2].length) }
        return TransformedText(AnnotatedString(masked), OffsetMapping.Identity)
    }
}

@Composable
fun kindLabel(kind: SourceKindItem): String = stringResource(
    when (kind) {
        SourceKindItem.XTREAM -> R.string.kind_xtream
        SourceKindItem.M3U_URL -> R.string.kind_m3u_url
        SourceKindItem.M3U_FILE -> R.string.kind_m3u_file
    },
)

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun AddSourceDialog(vm: SourcesViewModel, onDismiss: () -> Unit) {
    val state by vm.state.collectAsState()
    var pasted by remember { mutableStateOf("") }
    var name by remember { mutableStateOf("") }
    val first = remember { FocusRequester() }
    val emptyMsg = stringResource(R.string.add_empty)
    var localError by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(Unit) { first.tryRequest() }
    fun submit() {
        if (state.adding) return
        if (pasted.isBlank()) localError = emptyMsg else { localError = null; vm.add(pasted, name) }
    }
    var sawAdding by remember { mutableStateOf(false) }
    LaunchedEffect(state.adding) {
        if (state.adding) sawAdding = true else if (sawAdding && state.error == null) onDismiss()
    }

    Dialog(onDismissRequest = onDismiss) {
        Surface(shape = RoundedCornerShape(Dimens.CardRadius), colors = androidx.tv.material3.SurfaceDefaults.colors(containerColor = Palette.SurfaceLow)) {
            Column(Modifier.width(760.dp).padding(36.dp), verticalArrangement = Arrangement.spacedBy(18.dp)) {
                Text(stringResource(R.string.add_title), style = MaterialTheme.typography.headlineMedium)
                Field(stringResource(R.string.add_paste_hint), pasted, Modifier.focusRequester(first), HidePassword, KeyboardType.Uri, ImeAction.Next, 72.dp, {}) {
                    pasted = it
                    localError = null
                    vm.onPaste(it)
                }
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    val kind = state.pasteKind
                    if (kind != null) {
                        Chip(kindLabel(kind), container = Palette.Accent, content = Palette.OnAccent)
                        state.pasteUser?.let { Chip(stringResource(R.string.paste_user, it)) }
                    } else {
                        Text(state.pasteStatus ?: stringResource(R.string.add_supported), color = Palette.Muted, style = MaterialTheme.typography.bodySmall)
                    }
                }
                Field(stringResource(R.string.add_name_hint), name, Modifier, VisualTransformation.None, KeyboardType.Text, ImeAction.Done, 56.dp, { submit() }) { name = it }
                (localError ?: state.error)?.let { Text(it, color = Palette.Error) }
                Row(horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                    PButton(stringResource(if (state.adding) R.string.add_adding else R.string.add_button), { submit() }, primary = true, large = true, enabled = !state.adding)
                    PButton(stringResource(R.string.cancel), onDismiss, large = true)
                }
            }
        }
    }
}

@Composable
private fun Field(
    hint: String,
    value: String,
    modifier: Modifier,
    transformation: VisualTransformation,
    keyboard: KeyboardType,
    ime: ImeAction,
    height: androidx.compose.ui.unit.Dp,
    onDone: () -> Unit,
    onChange: (String) -> Unit,
) {
    var focused by remember { mutableStateOf(false) }
    val shape = RoundedCornerShape(12.dp)
    Box(
        Modifier.fillMaxWidth().heightIn(min = height).background(Palette.Background, shape)
            .border(BorderStroke(if (focused) Dimens.FocusBorder else 1.dp, if (focused) Palette.Accent else Palette.Muted), shape).padding(16.dp),
        contentAlignment = androidx.compose.ui.Alignment.CenterStart,
    ) {
        if (value.isEmpty()) Text(hint, color = Palette.Muted, style = MaterialTheme.typography.bodyLarge)
        BasicTextField(
            value = value,
            onValueChange = onChange,
            modifier = modifier.fillMaxWidth().onFocusChanged { focused = it.isFocused },
            singleLine = true,
            visualTransformation = transformation,
            keyboardOptions = KeyboardOptions(keyboardType = keyboard, imeAction = ime),
            keyboardActions = KeyboardActions(onDone = { onDone() }),
            textStyle = TextStyle(color = Color.White, fontSize = MaterialTheme.typography.bodyLarge.fontSize),
            cursorBrush = SolidColor(Palette.Accent),
        )
    }
}
