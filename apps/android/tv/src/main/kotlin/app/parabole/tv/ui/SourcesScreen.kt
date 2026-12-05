package app.parabole.tv.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.unit.dp
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.Text
import app.parabole.shared.SourcesViewModel
import uniffi.parabole_ffi.SourceItem
import uniffi.parabole_ffi.SourceKindItem

private fun kindLabel(k: SourceKindItem) = when (k) {
    SourceKindItem.XTREAM -> "Xtream"
    SourceKindItem.M3U_URL -> "M3U link"
    SourceKindItem.M3U_FILE -> "M3U file"
}

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun SourcesScreen(vm: SourcesViewModel) {
    val state by vm.state.collectAsState()
    var adding by remember { mutableStateOf(false) }
    var deleting by remember { mutableStateOf<SourceItem?>(null) }
    var autoOpened by remember { mutableStateOf(false) }
    val addFocus = remember { FocusRequester() }

    LaunchedEffect(state.loaded, state.sources.isEmpty()) {
        if (state.loaded && state.sources.isEmpty() && !autoOpened) {
            autoOpened = true
            adding = true
        }
        if (state.sources.isNotEmpty()) adding = false
    }
    LaunchedEffect(state.loaded) { if (state.loaded) addFocus.tryRequest() }

    Column(Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            FocusSurface(onClick = { adding = true }, modifier = Modifier.focusRequester(addFocus)) { Label("Add source") }
            if (state.sources.isNotEmpty()) FocusSurface(onClick = vm::refreshAll) { Label("Refresh all") }
        }
        state.error?.let { ErrorLine(it, vm::dismissError) }
        if (state.loaded && state.sources.isEmpty()) {
            Text(
                "No playlists yet. Choose Add source and paste an M3U link, or an Xtream login link such as http://host:8080/get.php?username=…&password=…",
                color = Muted,
                style = MaterialTheme.typography.bodyMedium,
            )
        }
        LazyColumn(verticalArrangement = Arrangement.spacedBy(10.dp)) {
            items(state.sources, key = { it.id }) { s ->
                SourceRow(s, onRefresh = { vm.refresh(s.id) }, onDelete = { deleting = s })
            }
        }
    }

    if (adding) {
        AddSourceDialog(vm, onDismiss = { adding = false })
    }
    deleting?.let { s ->
        ConfirmDialog("Delete \"${s.name}\"?", onConfirm = { vm.delete(s.id); deleting = null }, onDismiss = { deleting = null })
    }
}

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
private fun SourceRow(s: SourceItem, onRefresh: () -> Unit, onDelete: () -> Unit) {
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Column(Modifier.weight(1f)) {
            Text(s.name, style = MaterialTheme.typography.titleMedium)
            Text(listOfNotNull(kindLabel(s.kind), s.accountLine).joinToString(" · "), color = Muted)
            val status = when {
                s.refreshing -> "Refreshing…"
                s.refreshedAgo != null -> "Updated ${s.refreshedAgo}"
                else -> "Not refreshed yet"
            }
            Text(status, color = Muted)
            s.error?.let { Text(it, color = Accent) }
        }
        FocusSurface(onClick = onRefresh) { Label(if (s.refreshing) "…" else "Refresh") }
        FocusSurface(onClick = onDelete) { Label("Delete") }
    }
}

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun Label(text: String) = Text(text, Modifier.padding(horizontal = 22.dp, vertical = 10.dp))

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
private fun ErrorLine(text: String, onDismiss: () -> Unit) {
    FocusSurface(onClick = onDismiss) { Text(text, Modifier.padding(horizontal = 22.dp, vertical = 10.dp), color = Accent) }
}
