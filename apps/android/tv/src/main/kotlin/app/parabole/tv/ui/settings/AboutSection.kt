package app.parabole.tv.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.Text
import app.parabole.tv.R
import app.parabole.tv.ui.components.secondaryColor
import app.parabole.tv.ui.theme.Dimens

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun AboutSection() {
    val context = LocalContext.current
    val version = remember { runCatching { context.packageManager.getPackageInfo(context.packageName, 0).versionName }.getOrNull().orEmpty() }
    val core = remember { runCatching { uniffi.parabole_ffi.coreVersion() }.getOrDefault("") }
    Column(verticalArrangement = Arrangement.spacedBy(Dimens.GapSmall)) {
        Text(stringResource(R.string.app_name), style = MaterialTheme.typography.headlineSmall)
        Text(stringResource(R.string.about_version, version), style = MaterialTheme.typography.titleMedium)
        Text(stringResource(R.string.about_core, core), style = MaterialTheme.typography.titleMedium)
        Text(stringResource(R.string.about_body), style = MaterialTheme.typography.bodyLarge, color = secondaryColor())
    }
}
