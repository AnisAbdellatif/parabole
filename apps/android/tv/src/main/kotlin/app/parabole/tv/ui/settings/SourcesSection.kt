package app.parabole.tv.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.background
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRestorer
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.Text
import app.parabole.shared.SourcesViewModel
import app.parabole.tv.R
import app.parabole.tv.ui.components.Chip
import app.parabole.tv.ui.components.PButton
import app.parabole.tv.ui.components.secondaryColor
import app.parabole.tv.ui.theme.Dimens
import app.parabole.tv.ui.theme.Palette
import uniffi.parabole_ffi.SourceItem

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun SourcesSection(vm: SourcesViewModel, sectionList: FocusRequester) {
    val state by vm.state.collectAsState()
    var adding by remember { mutableStateOf(false) }
    var removing by remember { mutableStateOf<SourceItem?>(null) }
    Column(verticalArrangement = Arrangement.spacedBy(Dimens.Gap)) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text(stringResource(R.string.set_sources), style = MaterialTheme.typography.headlineSmall, modifier = Modifier.weight(1f))
            PButton(stringResource(R.string.src_add), { adding = true }, Modifier.focusProperties { left = sectionList }, icon = R.drawable.ic_add, primary = true)
        }
        LazyColumn(Modifier.focusRestorer(), verticalArrangement = Arrangement.spacedBy(Dimens.Gap), contentPadding = androidx.compose.foundation.layout.PaddingValues(vertical = 6.dp)) {
            items(state.sources, key = { it.id }) { s -> SourceCard(s, onRefresh = { vm.refresh(s.id) }, onRemove = { removing = s }) }
        }
    }
    if (adding) AddSourceDialog(vm, onDismiss = { adding = false })
    removing?.let { s ->
        ConfirmRemove(s.name, onConfirm = { vm.delete(s.id); removing = null }, onDismiss = { removing = null })
    }
}

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
private fun SourceCard(s: SourceItem, onRefresh: () -> Unit, onRemove: () -> Unit) {
    Column(Modifier.fillMaxWidth().background(Palette.SurfaceLow, RoundedCornerShape(Dimens.CardRadius)).padding(20.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Text(s.name, style = MaterialTheme.typography.titleLarge, maxLines = 1, modifier = Modifier.weight(1f, fill = false))
            Chip(kindLabel(s.kind))
            when {
                s.refreshing -> Chip(stringResource(R.string.src_refreshing), container = Palette.Accent, content = Palette.OnAccent)
                s.error != null -> Chip(stringResource(R.string.src_failed), container = Palette.Error, content = Palette.OnAccent)
                else -> Chip(stringResource(R.string.src_ok), container = Palette.Ok, content = Palette.OnAccent)
            }
        }
        s.accountLine?.let { Text(it, style = MaterialTheme.typography.bodyMedium, color = secondaryColor(), maxLines = 1) }
        Text(s.error ?: s.refreshedAgo?.replaceFirstChar { it.uppercase() } ?: stringResource(R.string.src_never), style = MaterialTheme.typography.bodyMedium, color = if (s.error != null) Palette.Error else secondaryColor(), maxLines = 2)
        Row(Modifier.padding(top = 8.dp), horizontalArrangement = Arrangement.spacedBy(Dimens.Gap)) {
            PButton(stringResource(R.string.src_refresh), onRefresh, icon = R.drawable.ic_refresh, enabled = !s.refreshing)
            PButton(stringResource(R.string.src_remove), onRemove, icon = R.drawable.ic_delete)
        }
    }
}

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
private fun ConfirmRemove(name: String, onConfirm: () -> Unit, onDismiss: () -> Unit) {
    Dialog(onDismissRequest = onDismiss) {
        Column(Modifier.width(520.dp).background(Palette.SurfaceLow, RoundedCornerShape(Dimens.CardRadius)).padding(28.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
            Text(stringResource(R.string.src_remove_title, name), style = MaterialTheme.typography.titleLarge)
            Text(stringResource(R.string.src_remove_body), style = MaterialTheme.typography.bodyLarge, color = secondaryColor())
            Row(Modifier.padding(top = 8.dp), horizontalArrangement = Arrangement.spacedBy(Dimens.Gap)) {
                PButton(stringResource(R.string.cancel), onDismiss, primary = true)
                PButton(stringResource(R.string.src_remove), onConfirm, icon = R.drawable.ic_delete)
            }
        }
    }
}
