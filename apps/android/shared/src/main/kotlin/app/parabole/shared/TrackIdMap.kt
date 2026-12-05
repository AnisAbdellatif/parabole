package app.parabole.shared

import uniffi.parabole_ffi.TrackItem
import uniffi.parabole_ffi.TrackKindItem

/** A track as the engine reports it: its own id (mpv `aid`, VLC es id) and raw language. */
class EngineTrack(val kind: TrackKindItem, val engineId: Long, val lang: String?, val title: String?, val selected: Boolean)

/** Gives engine tracks stable core ids (1, 2, … in report order) and maps a core id back to the engine id. */
class TrackIdMap {
    private var ids = HashMap<Long, Pair<TrackKindItem, Long>>()

    fun items(tracks: List<EngineTrack>): List<TrackItem> {
        val next = HashMap<Long, Pair<TrackKindItem, Long>>()
        val out = tracks.mapIndexed { i, t ->
            val core = i + 1L
            next[core] = t.kind to t.engineId
            TrackItem(core, t.kind, normalizeLang(t.lang), t.title?.takeIf { it.isNotBlank() }, t.selected)
        }
        ids = next
        return out
    }

    fun engineId(kind: TrackKindItem, coreId: Long?): Long? = coreId?.let { ids[it] }?.takeIf { it.first == kind }?.second
}

private val iso3to2 = mapOf(
    "eng" to "en", "fre" to "fr", "fra" to "fr", "ger" to "de", "deu" to "de", "spa" to "es", "ita" to "it", "por" to "pt",
    "dut" to "nl", "nld" to "nl", "rus" to "ru", "ara" to "ar", "tur" to "tr", "pol" to "pl", "ukr" to "uk", "cze" to "cs",
    "ces" to "cs", "gre" to "el", "ell" to "el", "rum" to "ro", "ron" to "ro", "hun" to "hu", "swe" to "sv", "nor" to "no",
    "dan" to "da", "fin" to "fi", "heb" to "he", "hin" to "hi", "jpn" to "ja", "kor" to "ko", "chi" to "zh", "zho" to "zh",
    "per" to "fa", "fas" to "fa", "alb" to "sq", "sqi" to "sq", "srp" to "sr", "hrv" to "hr", "bul" to "bg", "slo" to "sk",
    "slk" to "sk", "bos" to "bs", "cat" to "ca", "ind" to "id", "tha" to "th", "vie" to "vi",
)

/** ExoPlayer reports 2-letter codes, mpv and VLC 3-letter ones; one form keeps the core's saved language preference engine-independent. */
fun normalizeLang(raw: String?): String? {
    val l = raw?.trim()?.lowercase()?.substringBefore('-')?.substringBefore('_') ?: return null
    return when {
        l.isEmpty() || l == "und" || l == "unk" || l == "null" -> null
        l.length == 3 -> iso3to2[l] ?: l
        else -> l
    }
}
