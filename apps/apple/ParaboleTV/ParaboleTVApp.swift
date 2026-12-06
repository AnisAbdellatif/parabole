import ParaboleKit
import SwiftUI
import os
import UIKit

@Observable
@MainActor
final class AppState {
    let host: CoreHost
    let sourcesStore: SourcesStore
    let liveStore: LiveStore
    let playerModel: PlayerModel
    var hasLoadedInitial = false
    let suppressAutoAddSheet: Bool

    private let logger = Logger(subsystem: "app.parabole.tv", category: "app")

    init() throws {
        let host = try CoreHost(platform: .appleTv)
        self.host = host
        self.sourcesStore = SourcesStore(host: host, client: host.client)
        self.liveStore = LiveStore(host: host, client: host.client)
        self.playerModel = PlayerModel(host: host, client: host.client)
        #if DEBUG
        let args = DebugLaunchArgs.parse()
        self.suppressAutoAddSheet = args.addSource != nil || args.forceURL != nil
        #else
        self.suppressAutoAddSheet = false
        #endif
    }

    func startup() async {
        await sourcesStore.reload()
        await liveStore.reload()
        hasLoadedInitial = true

        #if DEBUG
        await runDebugLaunchArgs()
        #endif
    }

    #if DEBUG
    private func runDebugLaunchArgs() async {
        let args = DebugLaunchArgs.parse()
        if let forceURL = args.forceURL, let url = URL(string: forceURL) {
            logger.notice("debug forceUrl active")
            let req = PlayRequestItem(
                url: url.absoluteString,
                headers: [],
                userAgent: nil,
                startS: nil,
                media: .live,
                title: "Debug Stream",
                isLive: true
            )
            await playerModel.openDebugRequest(req)
            return
        }

        if let playlist = args.addSource {
            let added = await sourcesStore.addFromPaste(text: playlist, name: "Debug Playlist")
            if added {
                logger.notice("source added count=\(self.sourcesStore.sources.count)")
            }
            for _ in 0..<100 {
                if !sourcesStore.isAnyRefreshing && !liveStore.channels.isEmpty { break }
                try? await Task.sleep(for: .milliseconds(100))
            }
            await liveStore.reload()
            logger.notice("live channels=\(self.liveStore.channels.count)")
            if args.autoPlayFirst, let first = liveStore.channels.first {
                await playerModel.play(streamId: first.id, title: first.name)
            }
        }
    }
    #endif
}

#if DEBUG
private struct DebugLaunchArgs {
    let addSource: String?
    let autoPlayFirst: Bool
    let forceURL: String?

    static func parse() -> DebugLaunchArgs {
        let args = ProcessInfo.processInfo.arguments
        func value(for key: String) -> String? {
            if let idx = args.firstIndex(of: "-\(key)"), idx + 1 < args.count {
                return args[idx + 1]
            }
            return UserDefaults.standard.string(forKey: key)
        }
        let autoPlayRaw = value(for: "debugAutoPlayFirst")?.lowercased()
        let autoPlay = autoPlayRaw == "yes" || autoPlayRaw == "true" || autoPlayRaw == "1"
        return DebugLaunchArgs(
            addSource: value(for: "debugAddSource"),
            autoPlayFirst: autoPlay,
            forceURL: value(for: "debugForceUrl")
        )
    }
}
#endif

@main
struct ParaboleTVApp: App {
    @Environment(\.scenePhase) private var scenePhase
    @State private var appState: AppState?
    @State private var initError: String?

    init() {
        do {
            _appState = State(initialValue: try AppState())
        } catch {
            _initError = State(initialValue: AppError.from(error).text)
        }
    }

    var body: some Scene {
        WindowGroup {
            Group {
                if let appState {
                    RootView(appState: appState)
                        .task { await appState.startup() }
                        .onReceive(
                            NotificationCenter.default.publisher(for: UIApplication.willTerminateNotification)
                        ) { _ in
                            appState.host.closeSync()
                        }
                } else {
                    VStack(spacing: Theme.itemSpacing) {
                        Image(systemName: "exclamationmark.triangle")
                            .font(.system(size: 64))
                        Text("Unable to start Parabole")
                            .font(Theme.titleFont)
                        if let initError {
                            Text(initError)
                                .font(Theme.bodyFont)
                                .foregroundStyle(.secondary)
                        }
                    }
                    .padding(Theme.horizontalMargin)
                }
            }
            .onChange(of: scenePhase) { _, newPhase in
                guard let appState else { return }
                Task {
                    switch newPhase {
                    case .background: await appState.host.onBackground()
                    case .active: await appState.host.onForeground()
                    default: break
                    }
                }
            }
        }
    }
}
