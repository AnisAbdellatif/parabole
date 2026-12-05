import Foundation

public struct AppError: Error, Equatable, Sendable, LocalizedError {
    public let text: String

    public init(text: String) {
        self.text = text
    }

    public var errorDescription: String? { text }

    public static func from(_ error: Error) -> AppError {
        if let appError = error as? AppError {
            return appError
        }
        if let coreError = error as? CoreError {
            switch coreError {
            case .Invalid(let detail), .Network(let detail), .Storage(let detail):
                return AppError(text: detail)
            case .NotFound:
                return AppError(text: "Not found")
            case .Closed:
                return AppError(text: "Core is closed")
            }
        }
        return AppError(text: error.localizedDescription)
    }
}

public final class CoreClient: Sendable {
    private let core: ParaboleCore
    private let queue = DispatchQueue(label: "app.parabole.core", qos: .userInitiated)

    public init(core: ParaboleCore) {
        self.core = core
    }

    private func runThrowing<T: Sendable>(_ work: @escaping @Sendable (ParaboleCore) throws -> T) async throws -> T {
        let core = self.core
        return try await withCheckedThrowingContinuation { cont in
            queue.async {
                do {
                    cont.resume(returning: try work(core))
                } catch {
                    cont.resume(throwing: AppError.from(error))
                }
            }
        }
    }

    private func run<T: Sendable>(_ work: @escaping @Sendable () -> T) async -> T {
        await withCheckedContinuation { cont in
            queue.async {
                cont.resume(returning: work())
            }
        }
    }

    // MARK: - Lifecycle

    public func onBackground() async throws {
        try await runThrowing { try $0.onBackground() }
    }

    public func onForeground() async throws {
        try await runThrowing { try $0.onForeground() }
    }

    public func closeCore() async {
        let core = self.core
        await run { core.shutdown() }
    }

    // MARK: - Sources

    public func sources() async throws -> [SourceItem] {
        try await runThrowing { try $0.sources() }
    }

    public func addSource(draft: SourceDraft) async throws -> Int64 {
        try await runThrowing { try $0.addSource(draft: draft) }
    }

    public func deleteSource(id: Int64) async throws {
        try await runThrowing { try $0.deleteSource(id: id) }
    }

    public func refresh(id: Int64) async throws {
        try await runThrowing { try $0.refresh(id: id) }
    }

    public func refreshAll() async throws {
        try await runThrowing { try $0.refreshAll() }
    }

    public func inspectPaste(text: String) async -> PasteGuess {
        await run { detectPaste(text: text) }
    }

    // MARK: - Browse & EPG

    public func categories(source: Int64, media: MediaKind) async throws -> [CategoryItem] {
        try await runThrowing { try $0.categories(source: source, media: media) }
    }

    public func streams(
        source: Int64,
        media: MediaKind,
        categoryKey: String,
        offset: Int64,
        limit: Int64
    ) async throws -> StreamPage {
        try await runThrowing {
            try $0.selectCategory(source: source, media: media, categoryKey: categoryKey)
            return try $0.streams(
                source: source,
                media: media,
                categoryKey: categoryKey,
                offset: offset,
                limit: limit
            )
        }
    }

    public func favorites(media: MediaKind, offset: Int64, limit: Int64) async throws -> StreamPage {
        try await runThrowing { try $0.favorites(media: media, offset: offset, limit: limit) }
    }

    public func setFavorite(streamId: Int64, on: Bool) async throws {
        try await runThrowing { try $0.setFavorite(streamId: streamId, on: on) }
    }

    public func nowNext(streamIds: [Int64]) async throws -> [NowNextItem] {
        try await runThrowing { try $0.nowNext(streamIds: streamIds) }
    }

    // MARK: - Playback

    public func play(streamId: Int64) async throws {
        try await runThrowing { try $0.play(streamId: streamId) }
    }

    public func stop() async throws {
        try await runThrowing { try $0.stop() }
    }

    public func sessionRequest(_ session: PlaySession) async throws -> PlayRequestItem {
        try await runThrowing { _ in try session.request() }
    }

    public func sessionTick(_ session: PlaySession, report: TickReport) async -> [Directive] {
        await run { session.tick(report: report) }
    }

    public func sessionRetry(_ session: PlaySession) async -> PlayRequestItem? {
        await run { session.retry() }
    }

    public func sessionAutonextConfirm(_ session: PlaySession, playNow: Bool) async -> Bool {
        await run { session.autonextConfirm(playNow: playNow) }
    }

    public func sessionChannelStep(_ session: PlaySession, delta: Int32) async -> Int64? {
        await run { session.channelStep(delta: delta) }
    }

    public func sessionZapDigit(_ session: PlaySession, digit: UInt8) async -> ZapView {
        await run { session.zapDigit(d: digit) }
    }

    public func sessionZapPending(_ session: PlaySession) async -> ZapView? {
        await run { session.zapPending() }
    }

    public func sessionZapPoll(_ session: PlaySession) async -> Int64? {
        await run { session.zapPoll() }
    }

    public func sessionZapCommit(_ session: PlaySession) async -> Int64? {
        await run { session.zapCommit() }
    }

    public func sessionZapCancel(_ session: PlaySession) async {
        await run { session.zapCancel() }
    }

    public func sessionClose(_ session: PlaySession) async {
        await run { session.shutdown() }
    }
}
