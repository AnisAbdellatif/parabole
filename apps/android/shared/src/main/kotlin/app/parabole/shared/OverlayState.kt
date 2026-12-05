package app.parabole.shared

/** What the player shows on top of the video; at most one at a time. */
enum class Overlay { NONE, INFO, PANEL, QUICK, AUDIO, SUBTITLES }

/** Back closes only the topmost layer: pickers return to the quick bar, the rest to the bare video. */
fun Overlay.afterBack(): Overlay = when (this) {
    Overlay.AUDIO, Overlay.SUBTITLES -> Overlay.QUICK
    else -> Overlay.NONE
}

/** Index to focus when the channel panel opens: the playing channel, else the first row. */
fun panelStart(ids: List<Long>, playingId: Long?): Int = ids.indexOf(playingId).coerceAtLeast(0)

val speeds = listOf(1f, 1.25f, 1.5f, 2f, 0.75f)

fun nextSpeed(current: Float): Float = speeds[(speeds.indexOfFirst { it == current }.coerceAtLeast(-1) + 1) % speeds.size]
