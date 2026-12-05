import Foundation

/// Hops to the main actor and records that the callback arrived there.
final class MainActorListener: EventListener, Sendable {
    func onEvent(text: String) {
        let onMainThreadAtCall = Thread.isMainThread
        Task { @MainActor in
            MainActor.preconditionIsolated()
            SpikeLog.line("emitFromThread.event", "\(text) calledOnMain=\(onMainThreadAtCall) recordedOnMainActor=true")
        }
    }
}

enum FfiChecks {
    static func run() async {
        SpikeLog.line("coreVersion", coreVersion())

        let dir = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let db = dir.appendingPathComponent("spike.db").path
        let rt = await Task.detached { () -> String in
            do { return try dbRoundtrip(path: db) } catch { return "ERROR \(error)" }
        }.value
        SpikeLog.line("dbRoundtrip", rt)

        let fetched = await Task.detached { () -> String in
            do {
                let body = try fetchText(url: "https://test-streams.mux.dev/x36xhzz/x36xhzz.m3u8")
                return "ok first=\(body.prefix(40).replacingOccurrences(of: "\n", with: "\\n"))"
            } catch { return "ERROR \(error)" }
        }.value
        SpikeLog.line("fetchText", fetched)

        await Task.detached { emitFromThread(listener: MainActorListener(), count: 3) }.value
        try? await Task.sleep(for: .seconds(1))
        SpikeLog.line("emitFromThread", "returned")
    }
}
