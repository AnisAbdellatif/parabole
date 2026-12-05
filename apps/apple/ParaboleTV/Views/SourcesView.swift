import ParaboleKit
import SwiftUI

struct SourcesView: View {
    @Bindable var sourcesStore: SourcesStore
    @Binding var showAddSheet: Bool

    @State private var pendingDelete: SourceItem?

    var body: some View {
        NavigationStack {
            VStack(alignment: .leading, spacing: Theme.sectionSpacing) {
                headerBar

                if let error = sourcesStore.errorText {
                    errorBanner(error)
                }

                if sourcesStore.sources.isEmpty {
                    emptyState
                } else {
                    sourceList
                }
            }
            .padding(.horizontal, Theme.horizontalMargin)
            .padding(.vertical, Theme.verticalMargin)
            .sheet(isPresented: $showAddSheet) {
                AddSourceSheet(sourcesStore: sourcesStore, isPresented: $showAddSheet)
            }
            .confirmationDialog(
                "Delete \(pendingDelete?.name ?? "Source")?",
                isPresented: Binding(
                    get: { pendingDelete != nil },
                    set: { if !$0 { pendingDelete = nil } }
                ),
                titleVisibility: .visible
            ) {
                Button("Delete Source", role: .destructive) {
                    if let target = pendingDelete {
                        pendingDelete = nil
                        Task { await sourcesStore.delete(id: target.id) }
                    }
                }
                Button("Cancel", role: .cancel) {
                    pendingDelete = nil
                }
            } message: {
                Text("Channels and EPG data from this source will be removed.")
            }
        }
    }

    private var headerBar: some View {
        HStack(spacing: Theme.itemSpacing) {
            Text("Sources")
                .font(Theme.titleFont)
            Spacer()
            if !sourcesStore.sources.isEmpty {
                Button {
                    Task { await sourcesStore.refreshAll() }
                } label: {
                    Label("Refresh All", systemImage: "arrow.clockwise")
                        .font(Theme.bodyFont)
                }
                .disabled(sourcesStore.isAnyRefreshing)
            }
            Button {
                sourcesStore.clearError()
                showAddSheet = true
            } label: {
                Label("Add Source", systemImage: "plus")
                    .font(Theme.bodyFont)
            }
        }
    }

    private func errorBanner(_ error: String) -> some View {
        HStack {
            Image(systemName: "exclamationmark.triangle.fill")
                .foregroundStyle(.yellow)
            Text(error)
                .font(Theme.secondaryFont)
            Spacer()
            Button("Dismiss") {
                sourcesStore.clearError()
            }
            .font(Theme.secondaryFont)
        }
        .padding(20)
        .background(Color.red.opacity(0.25), in: RoundedRectangle(cornerRadius: Theme.cardRadius))
    }

    private var emptyState: some View {
        VStack(alignment: .leading, spacing: Theme.itemSpacing) {
            Spacer()
            Text("No Playlists Yet")
                .font(Theme.headlineFont)
            Text("Add an M3U playlist URL or an Xtream Codes link to load your live channels. Your password is never displayed.")
                .font(Theme.bodyFont)
                .foregroundStyle(.secondary)
            Button {
                sourcesStore.clearError()
                showAddSheet = true
            } label: {
                Label("Add Playlist", systemImage: "plus.circle.fill")
                    .font(Theme.bodyFont)
            }
            Spacer()
        }
    }

    private var sourceList: some View {
        ScrollView {
            LazyVStack(spacing: Theme.itemSpacing) {
                ForEach(sourcesStore.sources, id: \.id) { source in
                    sourceRow(source)
                }
            }
        }
    }

    private func sourceRow(_ source: SourceItem) -> some View {
        HStack(spacing: Theme.itemSpacing) {
            VStack(alignment: .leading, spacing: 8) {
                HStack(spacing: 16) {
                    Text(source.name)
                        .font(Theme.headlineFont)
                    Text(kindLabel(source.kind))
                        .font(Theme.secondaryFont)
                        .padding(.horizontal, 14)
                        .padding(.vertical, 4)
                        .background(Theme.surfaceColor, in: Capsule())
                    if sourcesStore.isRefreshing(source) {
                        ProgressView()
                    }
                }
                HStack(spacing: 20) {
                    if let account = source.accountLine {
                        Text(account)
                    }
                    if let ago = source.refreshedAgo {
                        Text(ago)
                    }
                }
                .font(Theme.secondaryFont)
                .foregroundStyle(.secondary)

                if let err = source.error {
                    Text(err)
                        .font(Theme.secondaryFont)
                        .foregroundStyle(.red)
                }
            }
            Spacer()
            Button {
                Task { await sourcesStore.refresh(id: source.id) }
            } label: {
                Label("Refresh", systemImage: "arrow.clockwise")
                    .font(Theme.bodyFont)
            }
            .disabled(sourcesStore.isRefreshing(source))

            Button(role: .destructive) {
                pendingDelete = source
            } label: {
                Label("Delete", systemImage: "trash")
                    .font(Theme.bodyFont)
            }
        }
        .padding(28)
        .background(Theme.surfaceColor, in: RoundedRectangle(cornerRadius: Theme.cardRadius))
    }

    private func kindLabel(_ kind: SourceKindItem) -> String {
        switch kind {
        case .xtream: "Xtream"
        case .m3uUrl: "M3U URL"
        case .m3uFile: "M3U File"
        }
    }
}
