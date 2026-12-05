import Foundation
import Observation

@Observable
@MainActor
public final class LiveStore: CustomStringConvertible, CustomDebugStringConvertible {
    public private(set) var sources: [SourceItem] = []
    public private(set) var selectedSourceId: Int64?
    public private(set) var categories: [CategoryItem] = []
    public private(set) var selectedCategoryKey: String?
    public private(set) var channels: [StreamItem] = []
    public private(set) var totalChannels: Int64 = 0
    public private(set) var isLoading: Bool = false
    public private(set) var errorText: String?

    public let pageSize: Int64 = 100
    public var hasMore: Bool { Int64(channels.count) < totalChannels }

    @ObservationIgnored private let host: CoreHost
    @ObservationIgnored private let client: CoreClient
    @ObservationIgnored private var observerId: UUID?
    @ObservationIgnored private var generation: UInt64 = 0

    public nonisolated var description: String { "LiveStore" }
    public nonisolated var debugDescription: String { "LiveStore" }

    public init(host: CoreHost, client: CoreClient) {
        self.host = host
        self.client = client
        self.observerId = host.addObserver { [weak self] event in
            self?.handle(event)
        }
    }

    deinit {
        let id = observerId
        let host = self.host
        if let id {
            Task { @MainActor in
                host.removeObserver(id)
            }
        }
    }

    public func reload() async {
        generation &+= 1
        let currentGen = generation
        isLoading = true
        errorText = nil
        defer { if generation == currentGen { isLoading = false } }

        do {
            let loadedSources = try await client.sources()
            guard generation == currentGen else { return }
            sources = loadedSources

            let sourceId: Int64? = if let current = selectedSourceId,
                loadedSources.contains(where: { $0.id == current }) {
                current
            } else {
                loadedSources.first?.id
            }
            selectedSourceId = sourceId

            guard let sourceId else {
                categories = []
                selectedCategoryKey = nil
                channels = []
                totalChannels = 0
                return
            }

            try await loadCategoriesAndFirstPage(sourceId: sourceId, generation: currentGen)
        } catch {
            if generation == currentGen { errorText = AppError.from(error).text }
        }
    }

    public func selectSource(_ sourceId: Int64) async {
        selectedSourceId = sourceId
        selectedCategoryKey = nil
        generation &+= 1
        let currentGen = generation
        isLoading = true
        errorText = nil
        defer { if generation == currentGen { isLoading = false } }
        do {
            try await loadCategoriesAndFirstPage(sourceId: sourceId, generation: currentGen)
        } catch {
            if generation == currentGen { errorText = AppError.from(error).text }
        }
    }

    public func selectCategory(_ key: String) async {
        guard let sourceId = selectedSourceId else { return }
        selectedCategoryKey = key
        generation &+= 1
        let currentGen = generation
        isLoading = true
        errorText = nil
        defer { if generation == currentGen { isLoading = false } }
        do {
            try await loadFirstPage(sourceId: sourceId, categoryKey: key, generation: currentGen)
        } catch {
            if generation == currentGen { errorText = AppError.from(error).text }
        }
    }

    public func loadNextPageIfNeeded(currentIndex: Int) async {
        guard currentIndex >= max(0, channels.count - 15) else { return }
        await loadNextPage()
    }

    public func loadNextPage() async {
        guard !isLoading, hasMore,
              let sourceId = selectedSourceId,
              let categoryKey = selectedCategoryKey else { return }
        let currentGen = generation
        let offset = Int64(channels.count)
        isLoading = true
        defer {
            if generation == currentGen {
                isLoading = false
            }
        }
        do {
            let page = try await client.streams(
                source: sourceId,
                media: .live,
                categoryKey: categoryKey,
                offset: offset,
                limit: pageSize
            )
            guard generation == currentGen else { return }
            let existing = Set(channels.map(\.id))
            let newRows = page.rows.filter { !existing.contains($0.id) }
            channels.append(contentsOf: newRows)
            totalChannels = page.total
        } catch {
            if generation == currentGen {
                errorText = AppError.from(error).text
            }
        }
    }

    public func toggleFavorite(streamId: Int64) async {
        guard let idx = channels.firstIndex(where: { $0.id == streamId }) else { return }
        let nextValue = !channels[idx].favorite
        errorText = nil
        do {
            try await client.setFavorite(streamId: streamId, on: nextValue)
            if let currentIdx = channels.firstIndex(where: { $0.id == streamId }) {
                channels[currentIdx].favorite = nextValue
            }
        } catch {
            errorText = AppError.from(error).text
        }
    }

    public func refreshNowNext() async {
        let ids = channels.map(\.id)
        guard !ids.isEmpty else { return }
        let currentGen = generation
        var updated: [Int64: NowNextItem] = [:]
        var start = 0
        while start < ids.count {
            let end = min(start + 500, ids.count)
            let batch = Array(ids[start..<end])
            do {
                let items = try await client.nowNext(streamIds: batch)
                for item in items {
                    updated[item.stream] = item
                }
            } catch {
                return
            }
            start = end
        }
        guard generation == currentGen else { return }
        for index in channels.indices {
            if let nn = updated[channels[index].id] {
                channels[index].now = nn.now
                channels[index].next = nn.next
            }
        }
    }

    private func loadCategoriesAndFirstPage(sourceId: Int64, generation currentGen: UInt64) async throws {
        let loadedCats = try await client.categories(source: sourceId, media: .live)
        guard generation == currentGen else { return }
        categories = loadedCats

        let catKey: String? = if let current = selectedCategoryKey,
            loadedCats.contains(where: { $0.key == current }) {
            current
        } else {
            loadedCats.first?.key
        }
        selectedCategoryKey = catKey

        guard let catKey else {
            channels = []
            totalChannels = 0
            return
        }

        try await loadFirstPage(sourceId: sourceId, categoryKey: catKey, generation: currentGen)
    }

    private func loadFirstPage(sourceId: Int64, categoryKey: String, generation currentGen: UInt64) async throws {
        let page = try await client.streams(
            source: sourceId,
            media: .live,
            categoryKey: categoryKey,
            offset: 0,
            limit: pageSize
        )
        guard generation == currentGen else { return }
        channels = page.rows
        totalChannels = page.total
    }

    private func handle(_ event: CoreEvent) {
        switch event {
        case .sourcesChanged:
            Task { await reload() }
        case .refreshDone(_, let error) where error == nil:
            Task { await reload() }
        case .epgChanged:
            Task { await refreshNowNext() }
        case .epgUpdated(_, let error) where error == nil:
            Task { await refreshNowNext() }
        default:
            break
        }
    }
}
