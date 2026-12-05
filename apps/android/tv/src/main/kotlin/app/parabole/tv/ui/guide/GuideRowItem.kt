package app.parabole.tv.ui.guide

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.Text
import app.parabole.tv.R
import app.parabole.tv.ui.components.FocusSurface
import app.parabole.tv.ui.components.secondaryColor
import app.parabole.tv.ui.theme.Palette
import uniffi.parabole_ffi.GridBlock
import uniffi.parabole_ffi.GridRow

val NameWidth = 190.dp
val RowHeight = 64.dp
private val BlockGap = 4.dp
private val MinBlock = 72.dp

/** One channel line: a name cell, then its programmes laid out at their fractional position of the window. */
@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun GuideRowItem(row: GridRow, timeline: Dp, onPlay: () -> Unit, onFocusBlock: (GridRow, GridBlock?) -> Unit, modifier: Modifier = Modifier) {
    Row(modifier.height(RowHeight), horizontalArrangement = Arrangement.spacedBy(BlockGap)) {
        FocusSurface(
            onClick = onPlay,
            modifier = Modifier.width(NameWidth - BlockGap).fillMaxHeight().onFocusChanged { if (it.isFocused) onFocusBlock(row, null) },
        ) {
            Text(row.name, Modifier.padding(horizontal = 14.dp).align(Alignment.CenterStart), style = MaterialTheme.typography.titleSmall, maxLines = 2)
        }
        Box(Modifier.width(timeline).fillMaxHeight()) {
            if (row.blocks.isEmpty()) {
                Text(stringResource(R.string.guide_no_guide), Modifier.align(Alignment.CenterStart).padding(start = 12.dp), style = MaterialTheme.typography.bodyMedium, color = secondaryColor())
            }
            // shortcut: slivers under MinBlock are not drawn (widening them overlaps the next block); the Later/Earlier shift reveals them
            row.blocks.filter { timeline * it.w - BlockGap >= MinBlock }.forEach { b ->
                val w = timeline * b.w - BlockGap
                FocusSurface(
                    onClick = onPlay,
                    selected = b.now,
                    scale = 1f,
                    modifier = Modifier.offset(x = timeline * b.x).width(w).fillMaxHeight()
                        .onFocusChanged { if (it.isFocused) onFocusBlock(row, b) }
                        .semantics { contentDescription = "${row.name}, ${b.title}, ${b.time}" },
                ) {
                    Column(Modifier.padding(horizontal = 10.dp, vertical = 6.dp).align(Alignment.CenterStart)) {
                        Text(b.title, style = MaterialTheme.typography.bodyMedium, maxLines = 1, overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis)
                        if (w > 120.dp) Text(b.time, style = MaterialTheme.typography.bodySmall, color = if (b.now) Palette.AccentFocus else secondaryColor(), maxLines = 1)
                    }
                }
            }
        }
    }
}
