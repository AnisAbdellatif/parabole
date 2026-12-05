@preconcurrency import AVFoundation
import Foundation

extension AVPlayerEngine {
    func buildProbe(item: AVPlayerItem, positionS: Double?) -> ProbeItem {
        let selection = item.currentMediaSelection
        let selectedAudio = audibleGroup.flatMap { selection.selectedMediaOption(in: $0) }
        let selectedSub = legibleGroup.flatMap { selection.selectedMediaOption(in: $0) }

        var tracks: [TrackItem] = audibleOptions.map { id, option in
            TrackItem(
                id: id,
                kind: .audio,
                lang: option.extendedLanguageTag ?? option.locale?.language.languageCode?.identifier,
                title: option.displayName,
                selected: selectedAudio == option
            )
        }
        tracks.append(contentsOf: legibleOptions.map { id, option in
            TrackItem(
                id: id,
                kind: .sub,
                lang: option.extendedLanguageTag ?? option.locale?.language.languageCode?.identifier,
                title: option.displayName,
                selected: selectedSub == option
            )
        })

        let size = item.presentationSize
        let bufferS: Double? = item.loadedTimeRanges.first?.timeRangeValue.bufferAhead(current: item.currentTime())
        return ProbeItem(
            tracks: tracks,
            timePos: positionS,
            videoCodec: nil,
            width: size.width > 0 ? Int64(size.width.rounded()) : nil,
            height: size.height > 0 ? Int64(size.height.rounded()) : nil,
            fps: nil,
            videoBitrate: nil,
            channels: nil,
            bufferS: bufferS
        )
    }

    public static func mapError(_ error: Error?) -> String {
        var current = error as NSError?
        while let err = current {
            let unsupported =
                (err.domain == AVFoundationErrorDomain && (err.code == -11850 || err.code == -11828))
                || (err.domain == NSOSStatusErrorDomain && (err.code == -12939 || err.code == -12847 || err.code == -16976))
                || (err.code == -12939 || err.code == -11850 || err.code == -11828)
            if unsupported {
                return "This stream format needs the MPV engine (not available yet)"
            }
            current = err.userInfo[NSUnderlyingErrorKey] as? NSError
        }
        return error?.localizedDescription ?? "Playback failed"
    }
}

private extension CMTimeRange {
    func bufferAhead(current: CMTime) -> Double? {
        let end = CMTimeAdd(start, duration).seconds
        let cur = current.seconds
        guard end.isFinite, cur.isFinite else { return nil }
        return max(0, end - cur)
    }
}
