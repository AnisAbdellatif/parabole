import Foundation
import os

/// Logs `name=result` to os.Logger and Documents/spike-results.txt.
enum SpikeLog {
    private static let logger = Logger(subsystem: "app.parabole.spike", category: "SPIKE")
    private static let lock = NSLock()
    private static let file = FileManager.default
        .urls(for: .documentDirectory, in: .userDomainMask)[0]
        .appendingPathComponent("spike-results.txt")

    static func reset() {
        lock.withLock { try? Data().write(to: file) }
    }

    static func line(_ name: String, _ result: String) {
        let text = "\(name)=\(result)"
        logger.notice("\(text, privacy: .public)")
        lock.withLock {
            guard let data = (text + "\n").data(using: .utf8),
                  let h = try? FileHandle(forWritingTo: file) else { return }
            defer { try? h.close() }
            _ = try? h.seekToEnd()
            try? h.write(contentsOf: data)
        }
    }
}
