import AVFoundation
import Foundation

/// Plays the `-url` launch argument and logs AVPlayerItem outcome. Logs only the URL host+path, never the query.
@MainActor @Observable
final class PlayerProbe {
    var player: AVPlayer?

    func start(urlString: String?) async {
        guard let s = urlString, let url = URL(string: s) else { return }
        SpikeLog.line("player url", "\(url.host() ?? "?")\(url.path())")
        let item = AVPlayerItem(url: url)
        let p = AVPlayer(playerItem: item)
        player = p
        p.play()

        let began = ContinuousClock.now
        var reported = false
        while ContinuousClock.now - began < .seconds(15) {
            if item.status == .readyToPlay {
                SpikeLog.line("player status", "readyToPlay within15s=true after=\(ContinuousClock.now - began)")
                SpikeLog.line("player presentationSize", "\(item.presentationSize)")
                reported = true
                break
            }
            if item.status == .failed {
                SpikeLog.line("player status", "failed within15s=false error=\(describe(item.error))")
                reported = true
                break
            }
            try? await Task.sleep(for: .milliseconds(100))
        }
        if !reported { SpikeLog.line("player status", "unknown within15s=false rawStatus=\(item.status.rawValue)") }

        try? await Task.sleep(for: .seconds(4))
        SpikeLog.line("player after4s", "time=\(p.currentTime().seconds) rate=\(p.rate) size=\(item.presentationSize) status=\(item.status.rawValue) error=\(item.error == nil ? "none" : describe(item.error))")
        if let ev = item.errorLog()?.events.last {
            SpikeLog.line("player errorLog", "code=\(ev.errorStatusCode) domain=\(ev.errorDomain) comment=\(ev.errorComment ?? "-")")
        }
    }

    private func describe(_ error: Error?) -> String {
        guard let e = error as NSError? else { return "nil" }
        let under = (e.userInfo[NSUnderlyingErrorKey] as? NSError).map { " underlying=\($0.domain)/\($0.code) \($0.localizedDescription)" } ?? ""
        return "\(e.localizedDescription) domain=\(e.domain) code=\(e.code)\(under)"
    }
}
