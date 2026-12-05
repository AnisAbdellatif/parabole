package app.parabole.tv.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.Switch
import androidx.tv.material3.Text
import app.parabole.shared.AppSettings
import app.parabole.shared.PlayerEngineId
import kotlinx.coroutines.flow.StateFlow
import app.parabole.tv.R
import app.parabole.tv.ui.components.FocusSurface
import app.parabole.tv.ui.components.secondaryColor
import app.parabole.tv.ui.theme.Dimens

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun PlaybackSection(settings: AppSettings, engines: Set<PlayerEngineId>, activeEngine: StateFlow<PlayerEngineId>) {
    val resume by settings.resumeLast.collectAsState()
    Column(verticalArrangement = Arrangement.spacedBy(Dimens.Gap)) {
        Text(stringResource(R.string.set_playback), style = MaterialTheme.typography.headlineSmall)
        FocusSurface(onClick = { settings.setResumeLast(!resume) }, modifier = Modifier.fillMaxWidth()) {
            Row(Modifier.padding(horizontal = 24.dp, vertical = 18.dp), verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text(stringResource(R.string.play_resume_title), style = MaterialTheme.typography.titleMedium)
                    Text(stringResource(R.string.play_resume_body), style = MaterialTheme.typography.bodyMedium, color = secondaryColor())
                }
                Switch(checked = resume, onCheckedChange = null)
            }
        }
        EngineSection(settings, engines, activeEngine)
    }
}
