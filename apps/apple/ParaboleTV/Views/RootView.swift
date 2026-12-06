import ParaboleKit
import SwiftUI

enum RootTab: Hashable {
    case live
    case sources
}

struct RootView: View {
    @Bindable var appState: AppState
    @State private var selectedTab: RootTab = .live
    @State private var showAddOnFirstRun = false
    @State private var checkedFirstRun = false

    var body: some View {
        TabView(selection: $selectedTab) {
            LiveView(
                liveStore: appState.liveStore,
                playerModel: appState.playerModel,
                onOpenSources: { selectedTab = .sources }
            )
            .tabItem {
                Label("Live", systemImage: "tv")
            }
            .tag(RootTab.live)

            SourcesView(
                sourcesStore: appState.sourcesStore,
                showAddSheet: $showAddOnFirstRun
            )
            .tabItem {
                Label("Sources", systemImage: "list.bullet.rectangle")
            }
            .tag(RootTab.sources)
        }
        .onChange(of: appState.hasLoadedInitial) { _, loaded in
            guard loaded, !checkedFirstRun else { return }
            checkedFirstRun = true
            if appState.sourcesStore.sources.isEmpty && !appState.suppressAutoAddSheet {
                selectedTab = .sources
                showAddOnFirstRun = true
            }
        }
        .fullScreenCover(isPresented: Binding(
            get: { appState.playerModel.isPresenting },
            set: { presented in
                if !presented {
                    Task { await appState.playerModel.close() }
                }
            }
        )) {
            PlayerView(
                playerModel: appState.playerModel,
                liveStore: appState.liveStore
            )
        }
    }
}
