import ParaboleKit
import SwiftUI

struct LiveView: View {
    @Bindable var liveStore: LiveStore
    @Bindable var playerModel: PlayerModel
    let onOpenSources: () -> Void

    @Namespace private var liveNamespace
    @FocusState private var focusedTarget: FocusTarget?

    private enum FocusTarget: Hashable {
        case category(String)
        case channel(Int64)
    }

    var body: some View {
        Group {
            if liveStore.sources.isEmpty {
                emptyState
            } else {
                contentGrid
            }
        }
        .padding(.horizontal, Theme.horizontalMargin)
        .padding(.vertical, Theme.verticalMargin)
        .focusScope(liveNamespace)
    }

    private var emptyState: some View {
        VStack(alignment: .leading, spacing: Theme.itemSpacing) {
            Spacer()
            Text("No Live Channels")
                .font(Theme.titleFont)
            Text("Add a playlist source first to browse and watch live TV channels.")
                .font(Theme.bodyFont)
                .foregroundStyle(.secondary)
            Button("Go to Sources", action: onOpenSources)
                .font(Theme.bodyFont)
            Spacer()
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private var contentGrid: some View {
        HStack(alignment: .top, spacing: Theme.sectionSpacing) {
            categoryPane
                .frame(width: 400)
                .focusSection()

            channelPane
                .frame(maxWidth: .infinity)
                .focusSection()
        }
    }

    private var categoryPane: some View {
        VStack(alignment: .leading, spacing: Theme.itemSpacing) {
            if liveStore.sources.count > 1 {
                Picker("Source", selection: Binding(
                    get: { liveStore.selectedSourceId ?? 0 },
                    set: { newId in Task { await liveStore.selectSource(newId) } }
                )) {
                    ForEach(liveStore.sources, id: \.id) { src in
                        Text(src.name).tag(src.id)
                    }
                }
                .font(Theme.bodyFont)
            }

            Text("Categories")
                .font(Theme.headlineFont)

            ScrollView {
                LazyVStack(alignment: .leading, spacing: 14) {
                    ForEach(liveStore.categories, id: \.key) { category in
                        let isSelected = category.key == liveStore.selectedCategoryKey
                        Button {
                            Task { await liveStore.selectCategory(category.key) }
                        } label: {
                            HStack {
                                Text(category.name)
                                    .font(Theme.bodyFont)
                                    .lineLimit(1)
                                Spacer()
                                Text("\(category.count)")
                                    .font(Theme.secondaryFont)
                                    .foregroundStyle(.secondary)
                            }
                            .padding(.horizontal, 20)
                            .padding(.vertical, 14)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .background(
                                isSelected ? Theme.accentColor.opacity(0.3) : Theme.surfaceColor,
                                in: RoundedRectangle(cornerRadius: 12)
                            )
                        }
                        .buttonStyle(.card)
                        .focused($focusedTarget, equals: .category(category.key))
                    }
                }
            }
        }
    }

    private var channelPane: some View {
        VStack(alignment: .leading, spacing: Theme.itemSpacing) {
            HStack {
                Text("Channels")
                    .font(Theme.headlineFont)
                if liveStore.totalChannels > 0 {
                    Text("(\(liveStore.totalChannels))")
                        .font(Theme.secondaryFont)
                        .foregroundStyle(.secondary)
                }
                Spacer()
                if liveStore.isLoading {
                    ProgressView()
                }
            }

            if let err = liveStore.errorText {
                Text(err)
                    .font(Theme.secondaryFont)
                    .foregroundStyle(.red)
            }

            if liveStore.channels.isEmpty && !liveStore.isLoading {
                Text("No channels in this category.")
                    .font(Theme.bodyFont)
                    .foregroundStyle(.secondary)
                    .padding(.top, 40)
                Spacer()
            } else {
                ScrollView {
                    let columns = [GridItem(.adaptive(minimum: 420), spacing: Theme.itemSpacing)]
                    LazyVGrid(columns: columns, spacing: Theme.itemSpacing) {
                        ForEach(Array(liveStore.channels.enumerated()), id: \.element.id) { index, channel in
                            ChannelCard(
                                channel: channel,
                                onPlay: {
                                    Task { await playerModel.play(streamId: channel.id, title: channel.name) }
                                },
                                onToggleFavorite: {
                                    Task { await liveStore.toggleFavorite(streamId: channel.id) }
                                }
                            )
                            .focused($focusedTarget, equals: .channel(channel.id))
                            .prefersDefaultFocus(index == 0, in: liveNamespace)
                            .onChange(of: focusedTarget) { _, target in
                                if target == .channel(channel.id) {
                                    Task { await liveStore.loadNextPageIfNeeded(currentIndex: index) }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

private struct ChannelCard: View {
    let channel: StreamItem
    let onPlay: () -> Void
    let onToggleFavorite: () -> Void

    var body: some View {
        Button(action: onPlay) {
            HStack(spacing: 20) {
                channelLogo
                VStack(alignment: .leading, spacing: 6) {
                    HStack(spacing: 10) {
                        Text(channel.name)
                            .font(Theme.bodyFont)
                            .lineLimit(1)
                        if channel.favorite {
                            Image(systemName: "star.fill")
                                .foregroundStyle(.yellow)
                        }
                    }
                    if let now = channel.now, !now.isEmpty {
                        Text("Now: \(now)")
                            .font(Theme.secondaryFont)
                            .foregroundStyle(.secondary)
                            .lineLimit(1)
                    }
                    if let next = channel.next, !next.isEmpty {
                        Text("Next: \(next)")
                            .font(Theme.secondaryFont)
                            .foregroundStyle(.tertiary)
                            .lineLimit(1)
                    }
                }
                Spacer(minLength: 0)
            }
            .padding(20)
            .frame(maxWidth: .infinity, minHeight: 112, alignment: .leading)
            .background(Theme.surfaceColor, in: RoundedRectangle(cornerRadius: Theme.cardRadius))
        }
        .buttonStyle(.card)
        .contextMenu {
            Button(channel.favorite ? "Remove from Favorites" : "Add to Favorites", action: onToggleFavorite)
        }
    }

    @ViewBuilder
    private var channelLogo: some View {
        if let raw = channel.logoUrl,
           let url = URL(string: raw),
           let scheme = url.scheme?.lowercased(),
           scheme == "http" || scheme == "https" {
            AsyncImage(url: url) { phase in
                switch phase {
                case .success(let image):
                    image.resizable().scaledToFit()
                default:
                    fallbackIcon
                }
            }
            .frame(width: 84, height: 64)
            .clipShape(RoundedRectangle(cornerRadius: 10))
        } else {
            fallbackIcon
                .frame(width: 84, height: 64)
        }
    }

    private var fallbackIcon: some View {
        RoundedRectangle(cornerRadius: 10)
            .fill(Color.white.opacity(0.08))
            .overlay {
                Image(systemName: "tv")
                    .font(.system(size: 28))
                    .foregroundStyle(.secondary)
            }
    }
}
