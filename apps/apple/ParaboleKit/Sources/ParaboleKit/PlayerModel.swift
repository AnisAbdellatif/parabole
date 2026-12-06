import Foundation
import Observation
import os
#if os(tvOS) || os(iOS)
import UIKit
#endif

public struct AutoNextPrompt: Equatable, Sendable {
    public let seconds: UInt32
    public let title: String
}

@Observable
@MainActor
public final class PlayerModel: CustomStringConvertible, CustomDebugStringConvertible {
    public internal(set) var title: String = ""
    public internal(set) var isLive: Bool = false
    public internal(set) var streamId: Int64?
    public internal(set) var isPresenting: Bool = false
    public internal(set) var isPlaying: Bool = false
    public internal(set) var isLoading: Bool = false
    public internal(set) var positionSeconds: Double = 0
    public internal(set) var durationSeconds: Double?
    public internal(set) var videoWidth: Int64?
    public internal(set) var videoHeight: Int64?
    public internal(set) var tracks: [TrackItem] = []
    public internal(set) var toastText: String?
    public internal(set) var errorText: String?
    public internal(set) var autoNext: AutoNextPrompt?
    public internal(set) var zapView: ZapView?

    public let engine: any PlayerEngine

    @ObservationIgnored let client: CoreClient
    @ObservationIgnored private let host: CoreHost
    @ObservationIgnored var session: PlaySession?
    @ObservationIgnored private var observerId: UUID?
    @ObservationIgnored private var closerId: UUID?
    @ObservationIgnored var tickTask: Task<Void, Never>?
    @ObservationIgnored var toastTask: Task<Void, Never>?
    @ObservationIgnored var loggedReady = false
    @ObservationIgnored var loggedFailure: String?
    @ObservationIgnored private let logger = Logger(subsystem: "app.parabole.tv", category: "player")

    public nonisolated var description: String { "PlayerModel" }
    public nonisolated var debugDescription: String { "PlayerModel" }

    public init(host: CoreHost, client: CoreClient, engine: (any PlayerEngine)? = nil) {
        self.host = host
        self.client = client
        self.engine = engine ?? AVPlayerEngine()
        self.observerId = host.addObserver { [weak self] event in
            self?.handle(event)
        }
        self.closerId = host.registerSessionCloser(SessionCloser(
            closeAsync: { [weak self] in await self?.close() },
            closeSync: { [weak self] in self?.closeSync() }
        ))
    }

    deinit {
        let obsId = observerId
        let clsId = closerId
        let host = self.host
        let activeSession = session
        Task { @MainActor in
            if let obsId { host.removeObserver(obsId) }
            if let clsId { host.unregisterSessionCloser(clsId) }
        }
        activeSession?.shutdown()
    }

    public func play(streamId: Int64, title: String = "") async {
        isPresenting = true
        isLoading = true
        errorText = nil
        autoNext = nil
        loggedReady = false
        loggedFailure = nil
        if !title.isEmpty { self.title = title }
        do {
            try await client.play(streamId: streamId)
        } catch {
            isLoading = false
            setError(AppError.from(error).text)
        }
    }

    public func stepTick() async {
        guard let session else { return }
        let report = engine.report
        updateMetrics(from: report)

        let directives = await client.sessionTick(session, report: report)
        for directive in directives {
            await apply(directive)
        }
        if zapView != nil, let targetId = await client.sessionZapPoll(session) {
            zapView = nil
            await play(streamId: targetId)
        }
    }

    public func retry() async {
        guard let session, let request = await client.sessionRetry(session) else { return }
        errorText = nil
        loggedReady = false
        loggedFailure = nil
        isLoading = true
        await engine.open(request)
    }

    public func confirmAutoNext(playNow: Bool) async {
        guard let session else { return }
        autoNext = nil
        if !(await client.sessionAutonextConfirm(session, playNow: playNow)) {
            await close()
        }
    }

    public func selectTrack(kind: TrackKindItem, id: Int64?) { engine.select(kind: kind, id: id) }
    public func seek(by seconds: Double) async { if !isLive { await engine.seek(by: seconds) } }
    public func togglePlayPause() { engine.togglePlayPause() }

    public func close() async {
        cancelTasks()
        setIdleTimerDisabled(false)
        engine.close()
        let current = session
        session = nil
        if let current { await client.sessionClose(current) }
        resetState()
    }

    public func closeSync() {
        cancelTasks()
        setIdleTimerDisabled(false)
        engine.close()
        let current = session
        session = nil
        current?.shutdown()
        resetState()
    }

    func updateMetrics(from report: TickReport) {
        switch report.state {
        case .loading: isLoading = true; isPlaying = false
        case .playing: isLoading = false; isPlaying = true
        case .paused, .ended: isLoading = false; isPlaying = false
        case .failed(let detail): isLoading = false; isPlaying = false; setError(detail)
        }
        if let pos = report.positionS { positionSeconds = pos }
        durationSeconds = report.durationS
        if let probe = report.probe {
            tracks = probe.tracks
            videoWidth = probe.width
            videoHeight = probe.height
        }
        if isPlaying, !loggedReady, let w = videoWidth, let h = videoHeight {
            loggedReady = true
            logger.notice("player state=readyToPlay size=\(w)x\(h)")
        }
    }

    private func apply(_ directive: Directive) async {
        switch directive {
        case .reopen(let request), .switchTo(let request):
            isLoading = true
            loggedReady = false
            await engine.open(request)
        case .stop: await close()
        case .selectTrack(let kind, let id): engine.select(kind: kind, id: id)
        case .toast(let text): showToast(text)
        case .autoNext(let seconds, let title): autoNext = AutoNextPrompt(seconds: seconds, title: title)
        case .keepScreenOn(let on): setIdleTimerDisabled(on)
        case .gaveUp(let detail): isLoading = false; setError(detail)
        }
    }

    func setError(_ detail: String) {
        errorText = detail
        if loggedFailure != detail {
            loggedFailure = detail
            logger.error("player state=failed detail=\(detail, privacy: .public)")
        }
    }

    private func showToast(_ text: String) {
        toastText = text
        toastTask?.cancel()
        toastTask = Task { @MainActor [weak self] in
            try? await Task.sleep(for: .seconds(3))
            guard !Task.isCancelled else { return }
            self?.toastText = nil
        }
    }

    private func setIdleTimerDisabled(_ disabled: Bool) {
        #if os(tvOS) || os(iOS)
        UIApplication.shared.isIdleTimerDisabled = disabled
        #endif
    }
}
