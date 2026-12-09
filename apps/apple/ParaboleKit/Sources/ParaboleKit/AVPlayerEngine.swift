@preconcurrency import AVFoundation
import Foundation

@MainActor
public final class AVPlayerEngine: PlayerEngine {
    public let player: AVPlayer

    private var statusObservation: NSKeyValueObservation?
    private var endObserver: NSObjectProtocol?
    private var failObserver: NSObjectProtocol?
    private var stallObserver: NSObjectProtocol?
    private var trackLoadTask: Task<Void, Never>?

    private var isLive = false
    private var itemEnded = false
    private var terminalError: String?
    private var appliedStartSeek = false
    private var liveCushionS: Double = 0
    private var lastStallAt: TimeInterval = 0
    private var lastDecayAt: TimeInterval = 0
    private var lastLiveSeekAt: TimeInterval = 0
    private var catchupRate: Float = 1.0
    var audibleGroup: AVMediaSelectionGroup?
    var audibleOptions: [(id: Int64, option: AVMediaSelectionOption)] = []
    var legibleGroup: AVMediaSelectionGroup?
    var legibleOptions: [(id: Int64, option: AVMediaSelectionOption)] = []

    public init(player: AVPlayer = AVPlayer()) {
        self.player = player
    }

    public func open(_ request: PlayRequestItem) async {
        clearCurrentItem()
        isLive = request.isLive
        itemEnded = false
        terminalError = nil
        appliedStartSeek = false
        liveCushionS = 0
        lastStallAt = 0
        lastDecayAt = 0
        lastLiveSeekAt = 0
        catchupRate = 1.0

        guard let url = URL(string: request.url) else {
            terminalError = "Invalid stream URL"
            return
        }

        var httpHeaders: [String: String] = [:]
        for header in request.headers {
            httpHeaders[header.name] = header.value
        }
        var assetOptions: [String: Any] = [:]
        if let ua = request.userAgent, !ua.isEmpty {
            assetOptions[AVURLAssetHTTPUserAgentKey] = ua
            httpHeaders["User-Agent"] = ua
        }
        if !httpHeaders.isEmpty {
            assetOptions["AVURLAssetHTTPHeaderFieldsKey"] = httpHeaders
        }

        let options: [String: Any]? = assetOptions.isEmpty ? nil : assetOptions
        let asset = AVURLAsset(url: url, options: options)
        let item = AVPlayerItem(asset: asset)
        if request.isLive {
            item.preferredForwardBufferDuration = 1.5
            item.canUseNetworkResourcesForLiveStreamingWhilePaused = false
            item.audioTimePitchAlgorithm = .timeDomain
            if #available(tvOS 15.0, iOS 15.0, macOS 12.0, *) {
                item.automaticallyPreservesTimeOffsetFromLive = false
            }
        }

        observeItem(item, asset: asset, request: request)
        player.replaceCurrentItem(with: item)
        player.play()
    }

    public var report: TickReport {
        guard let item = player.currentItem else {
            let state: PlayerState = if let terminalError {
                .failed(detail: terminalError)
            } else {
                .loading
            }
            return TickReport(positionS: nil, durationS: nil, state: state, probe: nil)
        }

        let posSeconds = item.currentTime().seconds
        let positionS = (posSeconds.isFinite && posSeconds >= 0) ? posSeconds : nil

        let durSeconds = item.duration.seconds
        let durationS = (item.duration.isNumeric && durSeconds.isFinite && durSeconds > 0) ? durSeconds : nil

        let state: PlayerState
        if let terminalError {
            state = .failed(detail: terminalError)
        } else if itemEnded {
            state = .ended
        } else {
            switch item.status {
            case .unknown:
                state = .loading
            case .failed:
                state = .failed(detail: Self.mapError(item.error))
            case .readyToPlay:
                switch player.timeControlStatus {
                case .paused:
                    state = player.rate == 0 ? .paused : .loading
                case .waitingToPlayAtSpecifiedRate:
                    state = .loading
                case .playing:
                    state = .playing
                    if isLive {
                        updateLiveCatchup(item: item)
                    }
                @unknown default:
                    state = .playing
                }
            @unknown default:
                state = .loading
            }
        }

        return TickReport(
            positionS: positionS,
            durationS: durationS,
            state: state,
            probe: buildProbe(item: item, positionS: positionS)
        )
    }

    public func seek(by deltaSeconds: Double) async {
        guard let item = player.currentItem else { return }
        let current = item.currentTime().seconds
        guard current.isFinite else { return }
        let rawTarget = max(0, current + deltaSeconds)
        let target: Double
        if item.duration.isNumeric && item.duration.seconds.isFinite && item.duration.seconds > 0 {
            target = min(rawTarget, item.duration.seconds)
        } else {
            target = rawTarget
        }
        await player.seek(to: CMTime(seconds: target, preferredTimescale: 600))
    }

    public func togglePlayPause() {
        if player.timeControlStatus == .paused && player.rate == 0 {
            player.play()
        } else {
            player.pause()
        }
    }

    public func select(kind: TrackKindItem, id: Int64?) {
        guard let item = player.currentItem else { return }
        switch kind {
        case .audio:
            guard let group = audibleGroup, let id,
                  let match = audibleOptions.first(where: { $0.id == id }) else { return }
            item.select(match.option, in: group)
        case .sub:
            guard let group = legibleGroup else { return }
            if let id, let match = legibleOptions.first(where: { $0.id == id }) {
                item.select(match.option, in: group)
            } else if id == nil && group.allowsEmptySelection {
                item.select(nil, in: group)
            }
        case .video:
            break
        }
    }

    public func close() {
        clearCurrentItem()
        player.pause()
        player.replaceCurrentItem(with: nil)
        terminalError = nil
        itemEnded = false
    }

    private func clearCurrentItem() {
        statusObservation?.invalidate()
        statusObservation = nil
        if let endObserver {
            NotificationCenter.default.removeObserver(endObserver)
            self.endObserver = nil
        }
        if let failObserver {
            NotificationCenter.default.removeObserver(failObserver)
            self.failObserver = nil
        }
        if let stallObserver {
            NotificationCenter.default.removeObserver(stallObserver)
            self.stallObserver = nil
        }
        trackLoadTask?.cancel()
        trackLoadTask = nil
        audibleGroup = nil
        audibleOptions = []
        legibleGroup = nil
        legibleOptions = []
    }

    private func observeItem(_ item: AVPlayerItem, asset: AVURLAsset, request: PlayRequestItem) {
        statusObservation = item.observe(\.status, options: [.initial, .new]) { [weak self] observed, _ in
            Task { @MainActor [weak self] in
                guard let self, self.player.currentItem === observed else { return }
                switch observed.status {
                case .readyToPlay:
                    self.handleReady(observed, asset: asset, request: request)
                case .failed:
                    self.terminalError = Self.mapError(observed.error)
                default:
                    break
                }
            }
        }

        endObserver = NotificationCenter.default.addObserver(
            forName: .AVPlayerItemDidPlayToEndTime,
            object: item,
            queue: .main
        ) { [weak self] _ in
            Task { @MainActor [weak self] in
                self?.itemEnded = true
            }
        }

        failObserver = NotificationCenter.default.addObserver(
            forName: .AVPlayerItemFailedToPlayToEndTime,
            object: item,
            queue: .main
        ) { [weak self] note in
            let err = note.userInfo?[AVPlayerItemFailedToPlayToEndTimeErrorKey] as? Error
            Task { @MainActor [weak self] in
                self?.terminalError = Self.mapError(err)
            }
        }

        stallObserver = NotificationCenter.default.addObserver(
            forName: .AVPlayerItemPlaybackStalled,
            object: item,
            queue: .main
        ) { [weak self] _ in
            Task { @MainActor [weak self] in
                self?.handleLiveStall()
            }
        }
    }

    private func handleLiveStall() {
        guard isLive, let item = player.currentItem else { return }
        let now = ProcessInfo.processInfo.systemUptime
        lastStallAt = now
        lastDecayAt = now
        liveCushionS = min(2.0, liveCushionS + 0.4)
        if catchupRate != 1.0 {
            catchupRate = 1.0
            player.rate = 1.0
        }
        // Nudge AVPlayer out of transient server stalls; snap to live if a gap opened up.
        if let edge = liveEdgeSeconds(for: item) {
            let current = item.currentTime().seconds
            if current.isFinite, edge - current > 4.0 + liveCushionS {
                let target = max(0, edge - (0.5 + liveCushionS * 0.5))
                lastLiveSeekAt = now
                player.seek(to: CMTime(seconds: target, preferredTimescale: 600), toleranceBefore: .zero, toleranceAfter: .zero)
            }
        }
        if player.timeControlStatus != .paused {
            player.play()
        }
    }

    private func liveEdgeSeconds(for item: AVPlayerItem) -> Double? {
        guard let lastRange = item.seekableTimeRanges.last?.timeRangeValue else { return nil }
        let edge = lastRange.start.seconds + lastRange.duration.seconds
        return edge.isFinite && edge > 0 ? edge : nil
    }

    private func updateLiveCatchup(item: AVPlayerItem) {
        guard let edge = liveEdgeSeconds(for: item) else { return }
        let current = item.currentTime().seconds
        guard current.isFinite else { return }
        let behind = max(0, edge - current)
        let now = ProcessInfo.processInfo.systemUptime

        if liveCushionS > 0, now - lastStallAt >= 20, now - lastDecayAt >= 10 {
            lastDecayAt = now
            liveCushionS = max(0, liveCushionS - 0.25)
        }

        let effStop = 1.0 + liveCushionS
        let effStart = 1.6 + liveCushionS
        let effSeek = 5.0 + liveCushionS

        if behind > effSeek, now - lastLiveSeekAt >= 4 {
            lastLiveSeekAt = now
            let target = max(0, edge - (0.5 + liveCushionS * 0.5))
            player.seek(to: CMTime(seconds: target, preferredTimescale: 600), toleranceBefore: .zero, toleranceAfter: .zero)
            if catchupRate != 1.0 {
                catchupRate = 1.0
                player.rate = 1.0
            }
            return
        }

        if behind > effStart || (catchupRate > 1.0 && behind >= effStop) {
            let excess = max(0, behind - effStop)
            let raw = Float(min(1.30, max(1.04, 1.04 + excess * 0.12)))
            let quantized = (raw * 50).rounded() / 50
            if quantized != catchupRate {
                catchupRate = quantized
                player.rate = quantized
            }
        } else if catchupRate > 1.0 && behind < effStop {
            catchupRate = 1.0
            player.rate = 1.0
        }
    }

    private func handleReady(_ item: AVPlayerItem, asset: AVURLAsset, request: PlayRequestItem) {
        if !request.isLive, let startS = request.startS, startS > 0, !appliedStartSeek {
            appliedStartSeek = true
            player.seek(to: CMTime(seconds: startS, preferredTimescale: 600))
        }
        trackLoadTask?.cancel()
        trackLoadTask = Task { @MainActor [weak self] in
            let audible = try? await asset.loadMediaSelectionGroup(for: .audible)
            let legible = try? await asset.loadMediaSelectionGroup(for: .legible)
            guard let self, !Task.isCancelled, self.player.currentItem === item else { return }
            self.audibleGroup = audible
            self.audibleOptions = (audible?.options ?? []).enumerated().map { (Int64($0.offset + 1), $0.element) }
            self.legibleGroup = legible
            self.legibleOptions = (legible?.options ?? []).enumerated().map { (Int64(1000 + $0.offset + 1), $0.element) }
        }
    }
}
