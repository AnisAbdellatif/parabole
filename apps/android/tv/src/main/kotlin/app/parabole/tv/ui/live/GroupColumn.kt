package app.parabole.tv.ui.live

import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.graphics.Color
import app.parabole.shared.initialsOf
import app.parabole.tv.ui.theme.Dimens
import app.parabole.tv.ui.theme.Palette
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.focusRestorer
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.Icon
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.Text
import app.parabole.shared.FAVORITES_KEY
import app.parabole.shared.GroupEntry
import app.parabole.shared.RECENT_KEY
import app.parabole.tv.R
import app.parabole.tv.ui.components.FocusSurface
import app.parabole.tv.ui.components.secondaryColor
import kotlinx.coroutines.delay

private const val SELECT_DELAY_MS = 250L

/** Left column of groups with channel counts. Moving focus selects after a short pause so fast scrolling stays cheap. */
@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun GroupColumn(groups: List<GroupEntry>, selectedKey: String?, onSelect: (String) -> Unit, modifier: Modifier = Modifier) {
    var focusedKey by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(focusedKey) {
        val key = focusedKey ?: return@LaunchedEffect
        delay(SELECT_DELAY_MS)
        onSelect(key)
    }
    var hasFocus by remember { mutableStateOf(false) }
    val selectedFocus = remember { FocusRequester() }
    val width by animateDpAsState(if (hasFocus) 236.dp else 68.dp, tween(180), label = "groups")
    LazyColumn(
        modifier.width(width).background(if (hasFocus) Palette.Background else Color.Transparent, RoundedCornerShape(Dimens.CardRadius))
            .onFocusChanged { entering -> if (entering.hasFocus && !hasFocus) runCatching { selectedFocus.requestFocus() }; hasFocus = entering.hasFocus }.focusRestorer(),
        contentPadding = PaddingValues(vertical = 6.dp, horizontal = 6.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        items(groups, key = { it.key }) { g ->
            FocusSurface(
                onClick = { onSelect(g.key) },
                selected = g.key == selectedKey,
                modifier = Modifier.fillMaxWidth().then(if (g.key == selectedKey) Modifier.focusRequester(selectedFocus) else Modifier).onFocusChanged { if (it.isFocused) focusedKey = g.key }
                    .semantics { contentDescription = "${g.name}, ${g.count}" },
            ) {
                Row(Modifier.fillMaxWidth().padding(horizontal = 10.dp, vertical = 12.dp), verticalAlignment = Alignment.CenterVertically) {
                    Box(Modifier.width(32.dp), contentAlignment = Alignment.Center) {
                        when (g.key) {
                            FAVORITES_KEY -> Icon(painterResource(R.drawable.ic_star), null, Modifier.size(22.dp))
                            RECENT_KEY -> Icon(painterResource(R.drawable.ic_history), null, Modifier.size(22.dp))
                            else -> Text(initialsOf(g.name).take(1), style = MaterialTheme.typography.titleSmall)
                        }
                    }
                    if (hasFocus) {
                        Text(g.name, Modifier.weight(1f).padding(start = 10.dp), style = MaterialTheme.typography.titleSmall, maxLines = 1)
                        Text(g.count.toString(), style = MaterialTheme.typography.bodySmall, color = secondaryColor(), maxLines = 1, softWrap = false)
                    }
                }
            }
        }
    }
}
