import Foundation
import Observation

public struct PastePreview: Equatable, Sendable {
    public let status: String
    public let kind: SourceKindItem?
    public let suggestedName: String

    public init(status: String, kind: SourceKindItem?, suggestedName: String) {
        self.status = status
        self.kind = kind
        self.suggestedName = suggestedName
    }
}

@Observable
@MainActor
public final class SourcesStore: CustomStringConvertible, CustomDebugStringConvertible {
    public private(set) var sources: [SourceItem] = []
    public private(set) var refreshingIds: Set<Int64> = []
    public private(set) var isAdding: Bool = false
    public private(set) var errorText: String?

    @ObservationIgnored private let host: CoreHost
    @ObservationIgnored private let client: CoreClient
    @ObservationIgnored private var observerId: UUID?

    public nonisolated var description: String { "SourcesStore" }
    public nonisolated var debugDescription: String { "SourcesStore" }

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

    public func isRefreshing(_ source: SourceItem) -> Bool {
        source.refreshing || refreshingIds.contains(source.id)
    }

    public var isAnyRefreshing: Bool {
        !refreshingIds.isEmpty || sources.contains(where: \.refreshing)
    }

    public func clearError() {
        errorText = nil
    }

    public func reload() async {
        do {
            let loaded = try await client.sources()
            sources = loaded
            let active = Set(loaded.filter(\.refreshing).map(\.id))
            refreshingIds.formIntersection(active.union(refreshingIds))
        } catch {
            errorText = AppError.from(error).text
        }
    }

    public func inspectPaste(_ text: String) async -> PastePreview {
        let guess = await client.inspectPaste(text: text)
        return PastePreview(
            status: guess.status,
            kind: guess.kind,
            suggestedName: Self.defaultName(for: guess.url)
        )
    }

    @discardableResult
    public func addFromPaste(text: String, name: String? = nil) async -> Bool {
        isAdding = true
        defer { isAdding = false }
        errorText = nil

        let guess = await client.inspectPaste(text: text)
        guard let kind = guess.kind else {
            errorText = guess.status
            return false
        }

        let trimmedName = name?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        let resolvedName = trimmedName.isEmpty ? Self.defaultName(for: guess.url) : trimmedName
        let draft = SourceDraft(
            name: resolvedName,
            kind: kind,
            url: guess.url,
            username: guess.username,
            password: guess.password,
            epgUrl: nil
        )

        do {
            let newId = try await client.addSource(draft: draft)
            refreshingIds.insert(newId)
            await reload()
            return true
        } catch {
            errorText = AppError.from(error).text
            return false
        }
    }

    public func refresh(id: Int64) async {
        errorText = nil
        refreshingIds.insert(id)
        do {
            try await client.refresh(id: id)
        } catch {
            refreshingIds.remove(id)
            errorText = AppError.from(error).text
        }
    }

    public func refreshAll() async {
        errorText = nil
        for source in sources {
            refreshingIds.insert(source.id)
        }
        do {
            try await client.refreshAll()
        } catch {
            refreshingIds.removeAll()
            errorText = AppError.from(error).text
        }
    }

    public func delete(id: Int64) async {
        errorText = nil
        do {
            try await client.deleteSource(id: id)
            refreshingIds.remove(id)
            sources.removeAll { $0.id == id }
        } catch {
            errorText = AppError.from(error).text
        }
    }

    private func handle(_ event: CoreEvent) {
        switch event {
        case .sourcesChanged:
            Task { await reload() }
        case .refreshStarted(let source):
            refreshingIds.insert(source)
            Task { await reload() }
        case .refreshDone(let source, let error):
            refreshingIds.remove(source)
            if let error, !error.isEmpty {
                errorText = error
            }
            Task { await reload() }
        case .error(let detail):
            errorText = detail
        default:
            break
        }
    }

    private static func defaultName(for rawURL: String) -> String {
        let trimmed = rawURL.trimmingCharacters(in: .whitespacesAndNewlines)
        if let url = URL(string: trimmed), let host = url.host(), !host.isEmpty {
            return host
        }
        let file = URL(fileURLWithPath: trimmed).lastPathComponent
        if !file.isEmpty && file != "/" {
            return file
        }
        return "Playlist"
    }
}
