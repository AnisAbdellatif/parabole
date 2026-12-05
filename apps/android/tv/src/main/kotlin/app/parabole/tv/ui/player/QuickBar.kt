package app.parabole.tv.ui.player

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.Text
import app.parabole.shared.Overlay
import app.parabole.tv.R
import app.parabole.tv.ui.components.PButton
import app.parabole.tv.ui.components.tryRequest
import app.parabole.tv.ui.theme.Dimens
import app.parabole.tv.ui.theme.Palette
import uniffi.parabole_ffi.TrackItem

class QuickActions(
    val live: Boolean,
    val hasAudio: Boolean,
    val hasSubs: Boolean,
    val favorite: Boolean,
    val speed: Float,
    val open: (Overlay) -> Unit,
    val toggleFavorite: () -> Unit,
    val cycleSpeed: () -> Unit,
    val restart: () -> Unit,
    val playerName: String? = null,
    val switchPlayer: () -> Unit = {},
)

/** Row of actions above the bottom edge. Live: audio, subtitles, favourite, channels, info. VOD adds speed and start over. */
@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun QuickBar(a: QuickActions, modifier: Modifier = Modifier) {
    val first = remember { FocusRequester() }
    LaunchedEffect(Unit) { first.tryRequest() }
    Box(modifier.fillMaxWidth().background(Brush.verticalGradient(0f to Color.Transparent, 0.4f to Color(0xC005080B), 1f to Color(0xF205080B))).padding(horizontal = Dimens.SafeH, vertical = Dimens.SafeV).padding(top = 64.dp), contentAlignment = Alignment.Center) {
        Row(horizontalArrangement = Arrangement.spacedBy(Dimens.Gap)) {
            if (a.hasAudio) PButton(stringResource(R.string.player_audio), { a.open(Overlay.AUDIO) }, Modifier.focusRequester(first), icon = R.drawable.ic_audio)
            if (a.hasSubs) PButton(stringResource(R.string.player_subtitles), { a.open(Overlay.SUBTITLES) }, if (a.hasAudio) Modifier else Modifier.focusRequester(first), icon = R.drawable.ic_subtitles)
            PButton(
                stringResource(if (a.favorite) R.string.menu_remove_favorite else R.string.menu_add_favorite), a.toggleFavorite,
                if (a.hasAudio || a.hasSubs) Modifier else Modifier.focusRequester(first),
                icon = if (a.favorite) R.drawable.ic_star_border else R.drawable.ic_star,
            )
            if (a.live) PButton(stringResource(R.string.player_channels), { a.open(Overlay.PANEL) }, icon = R.drawable.ic_list)
            else {
                PButton(stringResource(R.string.player_speed, "%.2f".format(a.speed).trimEnd('0').trimEnd('.')), a.cycleSpeed, icon = R.drawable.ic_speed)
                PButton(stringResource(R.string.player_restart), a.restart, icon = R.drawable.ic_history)
            }
            a.playerName?.let { PButton(stringResource(R.string.player_engine, it), a.switchPlayer, icon = R.drawable.ic_settings) }
            PButton(stringResource(R.string.player_info), { a.open(Overlay.INFO) }, icon = R.drawable.ic_info)
        }
    }
}

/** Audio or subtitle choices; the selected track is marked and takes focus first. */
@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun TrackPicker(title: String, tracks: List<TrackItem>, offLabel: String?, noneSelected: Boolean, onPick: (Long?) -> Unit, modifier: Modifier = Modifier) {
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { focus.tryRequest() }
    val offFirst = offLabel != null
    Column(modifier.width(420.dp).background(Palette.Scrim, RoundedCornerShape(Dimens.CardRadius)).padding(20.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text(title, style = androidx.tv.material3.MaterialTheme.typography.titleLarge)
        LazyColumn(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            if (offFirst) item { PButton(offLabel!!, { onPick(null) }, if (noneSelected) Modifier.focusRequester(focus) else Modifier, icon = if (noneSelected) R.drawable.ic_check else null, primary = noneSelected) }
            items(tracks, key = { it.id }) { t ->
                val label = listOfNotNull(t.title, t.lang).joinToString(" · ").ifEmpty { stringResource(R.string.player_track, t.id.toInt()) }
                PButton(label, { onPick(t.id) }, if (t.selected) Modifier.focusRequester(focus) else Modifier, icon = if (t.selected) R.drawable.ic_check else null, primary = t.selected)
            }
        }
    }
}
