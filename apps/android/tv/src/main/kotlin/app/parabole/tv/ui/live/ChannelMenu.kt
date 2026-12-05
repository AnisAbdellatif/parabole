package app.parabole.tv.ui.live

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.Surface
import androidx.tv.material3.SurfaceDefaults
import androidx.tv.material3.Text
import app.parabole.tv.R
import app.parabole.tv.ui.components.PButton
import app.parabole.tv.ui.components.tryRequest
import app.parabole.tv.ui.theme.Dimens
import app.parabole.tv.ui.theme.Palette
import uniffi.parabole_ffi.StreamItem

/** Small options dialog for one channel: Play, add/remove favourite. */
@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun ChannelMenu(item: StreamItem, onPlay: () -> Unit, onFavorite: () -> Unit, onDismiss: () -> Unit) {
    val first = remember { FocusRequester() }
    LaunchedEffect(Unit) { first.tryRequest() }
    Dialog(onDismissRequest = onDismiss) {
        Surface(shape = RoundedCornerShape(Dimens.CardRadius), colors = SurfaceDefaults.colors(containerColor = Palette.SurfaceLow)) {
            Column(Modifier.width(420.dp).padding(28.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Text(item.name, style = MaterialTheme.typography.titleLarge, maxLines = 1)
                PButton(stringResource(R.string.menu_play), { onDismiss(); onPlay() }, Modifier.focusRequester(first), icon = R.drawable.ic_play, primary = true)
                PButton(
                    stringResource(if (item.favorite) R.string.menu_remove_favorite else R.string.menu_add_favorite),
                    { onFavorite(); onDismiss() },
                    icon = if (item.favorite) R.drawable.ic_star_border else R.drawable.ic_star,
                )
            }
        }
    }
}
