package app.parabole.shared

import androidx.media3.common.C
import androidx.media3.common.Format
import androidx.media3.common.Player
import androidx.media3.common.TrackSelectionOverride
import androidx.media3.common.Tracks
import uniffi.parabole_ffi.PlayerState
import uniffi.parabole_ffi.ProbeItem
import uniffi.parabole_ffi.TickReport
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
                out.add(TrackItem(next, kind, f.language?.takeIf { it != "und" }, f.label, group.isTrackSelected(i)))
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

internal fun playerState(player: Player, error: String?): PlayerState = when {
    error != null -> PlayerState.Failed(error)
    player.playbackState == Player.STATE_ENDED -> PlayerState.Ended
    player.playbackState == Player.STATE_READY -> if (player.playWhenReady) PlayerState.Playing else PlayerState.Paused
    else -> PlayerState.Loading
}

internal fun probe(player: Player, tracks: List<TrackItem>): ProbeItem {
    val buffered = (player.bufferedPosition - player.currentPosition).coerceAtLeast(0) / 1000.0
    val video = currentFormat(player.currentTracks, C.TRACK_TYPE_VIDEO)
    val audio = currentFormat(player.currentTracks, C.TRACK_TYPE_AUDIO)
    return ProbeItem(
        tracks = tracks,
        timePos = player.currentPosition / 1000.0,
        videoCodec = video?.sampleMimeType?.substringAfter('/')?.takeIf { it.isNotEmpty() },
        width = player.videoSize.width.takeIf { it > 0 }?.toLong(),
        height = player.videoSize.height.takeIf { it > 0 }?.toLong(),
        fps = video?.frameRate?.takeIf { it > 0 }?.toDouble(),
        videoBitrate = video?.bitrate?.takeIf { it > 0 }?.toDouble(),
        channels = audio?.channelCount?.takeIf { it > 0 }?.toLong(),
        bufferS = buffered,
    )
}

private fun currentFormat(tracks: Tracks, type: Int): Format? {
    for (g in tracks.groups) {
        if (g.type != type) continue
        for (i in 0 until g.length) if (g.isTrackSelected(i)) return g.getTrackFormat(i)
    }
    return null
}

internal fun report(player: Player, tracks: List<TrackItem>, error: String?): TickReport {
    val duration = player.duration.takeIf { it != C.TIME_UNSET && !player.isCurrentMediaItemLive }?.let { it / 1000.0 }
    return TickReport(player.currentPosition / 1000.0, duration, playerState(player, error), probe(player, tracks))
}
