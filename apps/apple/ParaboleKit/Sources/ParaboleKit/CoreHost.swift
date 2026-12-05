@_exported import ParaboleFFIBindings
import Foundation

private final class BridgeListener: EventListener, Sendable {
    private let continuation: AsyncStream<CoreEvent>.Continuation

    init(continuation: AsyncStream<CoreEvent>.Continuation) {
        self.continuation = continuation
    }

    func onEvent(event: CoreEvent) {
        continuation.yield(event)
    }
}

public struct SessionCloser: Sendable {
    let closeAsync: @MainActor () async -> Void
    let closeSync: @MainActor () -> Void

    public init(
        closeAsync: @escaping @MainActor () async -> Void,
        closeSync: @escaping @MainActor () -> Void
    ) {
        self.closeAsync = closeAsync
        self.closeSync = closeSync
    }
}

@MainActor
public final class CoreHost {
    public let core: ParaboleCore
    public let client: CoreClient
    private let continuation: AsyncStream<CoreEvent>.Continuation
    private var pumpTask: Task<Void, Never>?
    private var observers: [UUID: @MainActor (CoreEvent) -> Void] = [:]
    private var sessionClosers: [UUID: SessionCloser] = [:]
    private var isClosed = false

    public init(
        dataDir: URL? = nil,
        cacheDir: URL? = nil,
        platform: Platform = .appleTv,
        appVersion: String? = nil
    ) throws {
        let fm = FileManager.default
        let resolvedData = try dataDir ?? Self.defaultDirectory(.applicationSupportDirectory, fm: fm)
        let resolvedCache = try cacheDir ?? Self.defaultDirectory(.cachesDirectory, fm: fm)
        try fm.createDirectory(at: resolvedData, withIntermediateDirectories: true)
        try fm.createDirectory(at: resolvedCache, withIntermediateDirectories: true)

        let version = appVersion
            ?? (Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String)
            ?? "0.1.0"

        let (stream, continuation) = AsyncStream<CoreEvent>.makeStream()
        let listener = BridgeListener(continuation: continuation)
        let config = CoreConfig(
            dataDir: resolvedData.path,
            cacheDir: resolvedCache.path,
            platform: platform,
            appVersion: version
        )
        let core = try ParaboleCore.open(config: config, listener: listener)
        self.core = core
        self.client = CoreClient(core: core)
        self.continuation = continuation

        self.pumpTask = Task { @MainActor [weak self] in
            for await event in stream {
                guard let self, !self.isClosed else { break }
                for observer in self.observers.values {
                    observer(event)
                }
            }
        }
    }

    private static func defaultDirectory(
        _ directory: FileManager.SearchPathDirectory,
        fm: FileManager
    ) throws -> URL {
        guard let base = fm.urls(for: directory, in: .userDomainMask).first else {
            throw AppError(text: "Unable to resolve application directory")
        }
        return base.appendingPathComponent("parabole", isDirectory: true)
    }

    @discardableResult
    public func addObserver(_ handler: @escaping @MainActor (CoreEvent) -> Void) -> UUID {
        let id = UUID()
        observers[id] = handler
        return id
    }

    public func removeObserver(_ id: UUID) {
        observers.removeValue(forKey: id)
    }

    @discardableResult
    public func registerSessionCloser(_ closer: SessionCloser) -> UUID {
        let id = UUID()
        sessionClosers[id] = closer
        return id
    }

    public func unregisterSessionCloser(_ id: UUID) {
        sessionClosers.removeValue(forKey: id)
    }

    public func onBackground() async {
        try? await client.onBackground()
    }

    public func onForeground() async {
        try? await client.onForeground()
    }

    public func close() async {
        guard !isClosed else { return }
        isClosed = true
        let closers = Array(sessionClosers.values)
        sessionClosers.removeAll()
        for closer in closers {
            await closer.closeAsync()
        }
        continuation.finish()
        pumpTask?.cancel()
        pumpTask = nil
        observers.removeAll()
        await client.closeCore()
    }

    public func closeSync() {
        guard !isClosed else { return }
        isClosed = true
        let closers = Array(sessionClosers.values)
        sessionClosers.removeAll()
        for closer in closers {
            closer.closeSync()
        }
        continuation.finish()
        pumpTask?.cancel()
        pumpTask = nil
        observers.removeAll()
        core.shutdown()
    }
}
