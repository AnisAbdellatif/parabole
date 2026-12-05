package app.parabole.player.exo

import androidx.media3.common.C
import androidx.media3.common.Player
import androidx.media3.common.TrackSelectionOverride
import androidx.media3.common.Tracks
import app.parabole.shared.normalizeLang
import uniffi.parabole_ffi.TrackItem
import uniffi.parabole_ffi.TrackKindItem

/** Maps ExoPlayer tracks to the core's `TrackItem`s with ids of our own and back to selection overrides. */
class ExoTracks {
    private class Slot(val group: Tracks.Group, val index: Int)

    private val slots = HashMap<Long, Slot>()

    fun items(tracks: Tracks): List<TrackItem> {
        slots.clear()
        val out = ArrayList<TrackItem>()
        var next = 1L
        for (group in tracks.groups) {
            val kind = when (group.type) {
                C.TRACK_TYPE_AUDIO -> TrackKindItem.AUDIO
                C.TRACK_TYPE_TEXT -> TrackKindItem.SUB
                else -> continue
            }
            for (i in 0 until group.length) {
                if (!group.isTrackSupported(i)) continue
                val f = group.getTrackFormat(i)
                slots[next] = Slot(group, i)
                out.add(TrackItem(next, kind, normalizeLang(f.language), f.label, group.isTrackSelected(i)))
                next++
            }
        }
        return out
    }

    fun select(player: Player, kind: TrackKindItem, id: Long?) {
        val type = if (kind == TrackKindItem.AUDIO) C.TRACK_TYPE_AUDIO else C.TRACK_TYPE_TEXT
        val b = player.trackSelectionParameters.buildUpon()
        val slot = id?.let { slots[it] }
        if (slot == null) {
            b.clearOverridesOfType(type).setTrackTypeDisabled(type, true)
        } else {
            b.setTrackTypeDisabled(type, false).setOverrideForType(TrackSelectionOverride(slot.group.mediaTrackGroup, listOf(slot.index)))
        }
        player.trackSelectionParameters = b.build()
    }
}
