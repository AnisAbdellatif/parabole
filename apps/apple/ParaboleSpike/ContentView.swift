import AVKit
import SwiftUI

struct ContentView: View {
    @State private var probe = PlayerProbe()

    var body: some View {
        Group {
            if let player = probe.player {
                VideoPlayer(player: player)
            } else {
                Text("Parabole spike: no -url given")
            }
        }
        .task {
            SpikeLog.reset()
            await FfiChecks.run()
            await probe.start(urlString: UserDefaults.standard.string(forKey: "url"))
        }
    }
}
