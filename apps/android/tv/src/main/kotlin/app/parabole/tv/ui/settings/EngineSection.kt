package app.parabole.tv.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.tv.material3.Icon
import androidx.tv.material3.ListItem
import androidx.tv.material3.ListItemDefaults
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.Text
import app.parabole.shared.AppSettings
import app.parabole.shared.PlayerEngineId
import app.parabole.tv.R
import app.parabole.tv.ui.components.secondaryColor
import app.parabole.tv.ui.player.engineLabel
import app.parabole.tv.ui.theme.Dimens
import app.parabole.tv.ui.theme.Palette
import kotlinx.coroutines.flow.StateFlow

private val order = listOf(PlayerEngineId.AUTO, PlayerEngineId.EXOPLAYER, PlayerEngineId.EXOPLAYER_FFMPEG, PlayerEngineId.MPV, PlayerEngineId.VLC)

private fun description(id: PlayerEngineId) = when (id) {
    PlayerEngineId.AUTO -> R.string.engine_auto_body
    PlayerEngineId.EXOPLAYER -> R.string.engine_exo_body
    PlayerEngineId.EXOPLAYER_FFMPEG -> R.string.engine_ffmpeg_body
    PlayerEngineId.MPV -> R.string.engine_mpv_body
    PlayerEngineId.VLC -> R.string.engine_vlc_body
}

/** Radio list of the engines compiled into this build (AUTO always), plus the engine currently in use. */
@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun EngineSection(settings: AppSettings, available: Set<PlayerEngineId>, active: StateFlow<PlayerEngineId>) {
    val chosen by settings.playerEngine.collectAsState()
    val current by active.collectAsState()
    Column(verticalArrangement = Arrangement.spacedBy(Dimens.GapSmall)) {
        Text(stringResource(R.string.set_engine), style = MaterialTheme.typography.titleLarge)
        Text(stringResource(R.string.engine_active, stringResource(engineLabel(current))), style = MaterialTheme.typography.bodyMedium, color = secondaryColor())
        LazyColumn(verticalArrangement = Arrangement.spacedBy(6.dp), modifier = Modifier.padding(top = 4.dp)) {
            items(order.filter { it == PlayerEngineId.AUTO || it in available }, key = { it.key }) { id ->
                val selected = chosen == id || (id == PlayerEngineId.AUTO && chosen !in available && chosen != PlayerEngineId.AUTO)
                ListItem(
                    selected = selected,
                    onClick = { settings.setPlayerEngine(id) },
                    headlineContent = { Text(stringResource(engineLabel(id))) },
                    supportingContent = { Text(stringResource(description(id)), style = MaterialTheme.typography.bodySmall) },
                    trailingContent = { if (selected) Icon(painterResource(R.drawable.ic_check), null, Modifier.padding(end = 8.dp)) },
                    shape = ListItemDefaults.shape(RoundedCornerShape(Dimens.RowRadius)),
                    colors = ListItemDefaults.colors(
                        containerColor = Palette.Surface,
                        selectedContainerColor = Palette.Accent.copy(alpha = 0.22f),
                        focusedContainerColor = Palette.FocusFill,
                        focusedContentColor = Palette.OnFocusFill,
                        focusedSelectedContainerColor = Palette.FocusFill,
                        focusedSelectedContentColor = Palette.OnFocusFill,
                    ),
                )
            }
        }
    }
}
