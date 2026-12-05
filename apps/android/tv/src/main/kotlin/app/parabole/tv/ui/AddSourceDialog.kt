package app.parabole.tv.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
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

/** Same length as the input (so offsets map 1:1): the value of `password=` shows as dots. */
private object HidePassword : VisualTransformation {
    private val pattern = Regex("(password=)([^&\\s]*)", RegexOption.IGNORE_CASE)

    override fun filter(text: AnnotatedString): TransformedText {
        val masked = pattern.replace(text.text) { it.groupValues[1] + "•".repeat(it.groupValues[2].length) }
        return TransformedText(AnnotatedString(masked), OffsetMapping.Identity)
    }
}

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun AddSourceDialog(vm: SourcesViewModel, onDismiss: () -> Unit) {
    val state by vm.state.collectAsState()
    var pasted by remember { mutableStateOf("") }
    var name by remember { mutableStateOf("") }
    val first = remember { FocusRequester() }
    LaunchedEffect(Unit) { first.tryRequest() }

    Dialog(onDismissRequest = onDismiss) {
        Surface(shape = RoundedCornerShape(16.dp)) {
            Column(Modifier.width(720.dp).padding(32.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
                Text("Add source", style = MaterialTheme.typography.titleLarge)
                Field("Paste a playlist or Xtream link", pasted, Modifier.focusRequester(first), HidePassword, KeyboardType.Uri) {
                    pasted = it
                    vm.onPaste(it)
                }
                Text(state.pasteStatus ?: "Supported: M3U links, Xtream get.php links", color = Muted)
                Field("Name (optional)", name, Modifier, VisualTransformation.None, KeyboardType.Text) { name = it }
                state.error?.let { Text(it, color = Accent) }
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    FocusSurface(onClick = { if (!state.adding && pasted.isNotBlank()) vm.add(pasted, name) }) {
                        Label(if (state.adding) "Adding…" else "Add")
                    }
                    FocusSurface(onClick = onDismiss) { Label("Cancel") }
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
    onChange: (String) -> Unit,
) {
    var focused by remember { mutableStateOf(false) }
    val ring = if (focused) Accent else Muted
    Box(
        Modifier.fillMaxWidth().background(Color(0xFF0B1015), RoundedCornerShape(8.dp))
            .border(BorderStroke(if (focused) 3.dp else 1.dp, ring), RoundedCornerShape(8.dp)).padding(14.dp),
    ) {
        if (value.isEmpty()) Text(hint, color = Muted)
        BasicTextField(
            value = value,
            onValueChange = onChange,
            modifier = modifier.fillMaxWidth().onFocusChanged { focused = it.isFocused },
            singleLine = true,
            visualTransformation = transformation,
            keyboardOptions = KeyboardOptions(keyboardType = keyboard, imeAction = ImeAction.Next),
            textStyle = TextStyle(color = Color.White, fontSize = MaterialTheme.typography.bodyMedium.fontSize),
            cursorBrush = SolidColor(Accent),
        )
    }
}

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun ConfirmDialog(question: String, onConfirm: () -> Unit, onDismiss: () -> Unit) {
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { focus.tryRequest() }
    Dialog(onDismissRequest = onDismiss) {
        Surface(shape = RoundedCornerShape(16.dp)) {
            Column(Modifier.padding(32.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
                Text(question, style = MaterialTheme.typography.titleMedium)
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    FocusSurface(onClick = onConfirm, modifier = Modifier.focusRequester(focus)) { Label("Delete") }
                    FocusSurface(onClick = onDismiss) { Label("Cancel") }
                }
            }
        }
    }
}
