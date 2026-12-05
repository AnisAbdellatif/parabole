package app.parabole.tv.ui.player

import androidx.annotation.StringRes
import app.parabole.shared.PlayerEngineId
import app.parabole.tv.R

@StringRes
fun engineLabel(id: PlayerEngineId): Int = when (id) {
    PlayerEngineId.AUTO -> R.string.engine_auto
    PlayerEngineId.EXOPLAYER -> R.string.engine_exo
    PlayerEngineId.EXOPLAYER_FFMPEG -> R.string.engine_ffmpeg
    PlayerEngineId.MPV -> R.string.engine_mpv
    PlayerEngineId.VLC -> R.string.engine_vlc
}
