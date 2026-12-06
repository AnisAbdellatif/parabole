import AVFoundation
import Foundation
import XCTest
@testable import ParaboleKit

@MainActor
private final class FakePlayerEngine: PlayerEngine {
    var openedRequests: [PlayRequestItem] = []
    var selectedTracks: [(TrackKindItem, Int64?)] = []
    var closedCount = 0
    var seekDeltas: [Double] = []
    var toggleCount = 0
    var nextReport = TickReport(positionS: nil, durationS: nil, state: .loading, probe: nil)

    func open(_ request: PlayRequestItem) async {
        openedRequests.append(request)
    }

    var report: TickReport { nextReport }

    func seek(by deltaSeconds: Double) async {
        seekDeltas.append(deltaSeconds)
    }

    func togglePlayPause() {
        toggleCount += 1
    }

    func select(kind: TrackKindItem, id: Int64?) {
        selectedTracks.append((kind, id))
    }

    func close() {
        closedCount += 1
    }
}

@MainActor
final class ParaboleKitTests: XCTestCase {
    private func makeTempDir() throws -> URL {
        let dir = FileManager.default.temporaryDirectory
            .appendingPathComponent("parabole-kit-tests-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        addTeardownBlock {
            try? FileManager.default.removeItem(at: dir)
        }
        return dir
    }

    private func writeFixtureM3U(in dir: URL, newsCount: Int = 20, sportsCount: Int = 15, includeMovie: Bool = false) throws -> URL {
        var lines = ["#EXTM3U"]
        var chno = 1
        for i in 1...newsCount {
            lines.append(#"#EXTINF:-1 tvg-chno="\#(chno)" group-title="News",News \#(i)"#)
            lines.append("http://example.invalid/live/news_\(i).m3u8")
            chno += 1
        }
        for i in 1...sportsCount {
            lines.append(#"#EXTINF:-1 tvg-chno="\#(chno)" group-title="Sports",Sports \#(i)"#)
            lines.append("http://example.invalid/live/sports_\(i).m3u8")
            chno += 1
        }
        if includeMovie {
            lines.append(#"#EXTINF:-1 group-title="Movies",Sample Feature"#)
            lines.append("http://example.invalid/vod/feature.mp4")
        }
        let file = dir.appendingPathComponent("playlist.m3u")
        try lines.joined(separator: "\n").write(to: file, atomically: true, encoding: .utf8)
        return file
    }

    private func waitUntil(timeout: Duration = .seconds(10), _ condition: @MainActor () -> Bool) async throws {
        let deadline = ContinuousClock.now + timeout
        while ContinuousClock.now < deadline {
            if condition() { return }
            try await Task.sleep(for: .milliseconds(50))
        }
        XCTFail("Timed out waiting for condition")
    }

    func testSourcesAddRefreshAndPasswordRedaction() async throws {
        let dir = try makeTempDir()
        let m3u = try writeFixtureM3U(in: dir)
        let host = try CoreHost(
            dataDir: dir.appendingPathComponent("data"),
            cacheDir: dir.appendingPathComponent("cache"),
            platform: .appleTv,
            appVersion: "1.0.0-test"
        )
        let sources = SourcesStore(host: host, client: host.client)
        let live = LiveStore(host: host, client: host.client)
        let player = PlayerModel(host: host, client: host.client, engine: FakePlayerEngine())

        let added = await sources.addFromPaste(text: m3u.path, name: "Local Fixture")
        XCTAssertTrue(added)

        try await waitUntil {
            sources.sources.count == 1 && !sources.isAnyRefreshing
        }
        XCTAssertEqual(sources.sources[0].name, "Local Fixture")
        XCTAssertFalse(sources.sources[0].refreshing)

        let secret = "DistinctiveSecretPass987!"
        let xtreamPaste = "http://panel.invalid:8080/get.php?username=demo_user&password=\(secret)&type=m3u"
        let preview = await sources.inspectPaste(xtreamPaste)
        XCTAssertEqual(preview.kind, .xtream)
        XCTAssertFalse(preview.status.contains(secret))

        _ = await sources.addFromPaste(text: xtreamPaste, name: "Xtream Account")
        try await waitUntil {
            sources.sources.count == 2 && !sources.isAnyRefreshing
        }
        for item in sources.sources {
            XCTAssertFalse(String(reflecting: item).contains(secret))
        }
        XCTAssertFalse(String(describing: sources).contains(secret))
        XCTAssertFalse(String(reflecting: sources).contains(secret))
        XCTAssertFalse(String(describing: live).contains(secret))
        XCTAssertFalse(String(describing: player).contains(secret))

        await host.close()
    }

    func testLiveStoreCategoriesPagingAndFavoriteSurvivesReload() async throws {
        let dir = try makeTempDir()
        let m3u = try writeFixtureM3U(in: dir, newsCount: 105, sportsCount: 10)
        let dataDir = dir.appendingPathComponent("data")
        let cacheDir = dir.appendingPathComponent("cache")

        do {
            let host = try CoreHost(dataDir: dataDir, cacheDir: cacheDir)
            let sources = SourcesStore(host: host, client: host.client)
            let live = LiveStore(host: host, client: host.client)

            let added = await sources.addFromPaste(text: m3u.path, name: "Big List")
            XCTAssertTrue(added)
            try await waitUntil {
                sources.sources.count == 1 && !sources.isAnyRefreshing && !live.channels.isEmpty
            }

            XCTAssertEqual(live.categories.count, 2)
            XCTAssertLessThanOrEqual(live.channels.count, 100)
            XCTAssertEqual(live.channels.count, 100)
            XCTAssertEqual(live.totalChannels, 105)
            XCTAssertTrue(live.hasMore)

            await live.loadNextPage()
            XCTAssertEqual(live.channels.count, 105)
            XCTAssertFalse(live.hasMore)

            let targetId = live.channels[0].id
            await live.toggleFavorite(streamId: targetId)
            XCTAssertTrue(live.channels[0].favorite)

            await host.close()
        }

        // Reopen core in the same dataDir and verify favorite persists.
        do {
            let host = try CoreHost(dataDir: dataDir, cacheDir: cacheDir)
            let live = LiveStore(host: host, client: host.client)
            await live.reload()

            XCTAssertEqual(live.channels.count, 100)
            XCTAssertTrue(live.channels[0].favorite)
            await host.close()
        }
    }

    func testPlayerModelStopResumeAndIdempotentClose() async throws {
        let dir = try makeTempDir()
        let m3u = try writeFixtureM3U(in: dir, newsCount: 20, sportsCount: 15, includeMovie: true)
        let dataDir = dir.appendingPathComponent("data")
        let cacheDir = dir.appendingPathComponent("cache")

        var movieId: Int64 = 0

        // Session 1: play VOD, report playing at 250/1000s, close model BEFORE core.
        do {
            let host = try CoreHost(dataDir: dataDir, cacheDir: cacheDir)
            let sources = SourcesStore(host: host, client: host.client)
            let engine = FakePlayerEngine()
            let player = PlayerModel(host: host, client: host.client, engine: engine)

            let added = await sources.addFromPaste(text: m3u.path, name: "VOD List")
            XCTAssertTrue(added)
            try await waitUntil {
                sources.sources.count == 1 && !sources.isAnyRefreshing
            }

            let sourceId = sources.sources[0].id
            let movieCats = try await host.client.categories(source: sourceId, media: .movie)
            XCTAssertFalse(movieCats.isEmpty)
            let moviePage = try await host.client.streams(
                source: sourceId,
                media: .movie,
                categoryKey: movieCats[0].key,
                offset: 0,
                limit: 10
            )
            XCTAssertEqual(moviePage.rows.count, 1)
            movieId = moviePage.rows[0].id

            await player.play(streamId: movieId)
            try await waitUntil { engine.openedRequests.count == 1 }

            engine.nextReport = TickReport(positionS: nil, durationS: nil, state: .loading, probe: nil)
            await player.stepTick()

            engine.nextReport = TickReport(positionS: 250.0, durationS: 1000.0, state: .playing, probe: nil)
            await player.stepTick()
            XCTAssertTrue(player.isPlaying)

            await player.close()
            await player.close()
            XCTAssertFalse(player.isPresenting)
            XCTAssertEqual(engine.closedCount, 2)

            await host.close()
        }

        // Session 2: reopen core, play the same VOD item, verify startS > 0 and ended -> stop directive.
        do {
            let host = try CoreHost(dataDir: dataDir, cacheDir: cacheDir)
            let engine = FakePlayerEngine()
            let player = PlayerModel(host: host, client: host.client, engine: engine)

            await player.play(streamId: movieId)
            try await waitUntil { engine.openedRequests.count == 1 }

            let resumedStart = engine.openedRequests[0].startS ?? 0
            XCTAssertGreaterThan(resumedStart, 0)
            XCTAssertEqual(resumedStart, 250.0, accuracy: 0.5)

            engine.nextReport = TickReport(positionS: 250.0, durationS: 1000.0, state: .loading, probe: nil)
            await player.stepTick()
            engine.nextReport = TickReport(positionS: 999.0, durationS: 1000.0, state: .playing, probe: nil)
            await player.stepTick()
            engine.nextReport = TickReport(positionS: 1000.0, durationS: 1000.0, state: .ended, probe: nil)
            await player.stepTick()

            XCTAssertFalse(player.isPresenting)
            XCTAssertGreaterThanOrEqual(engine.closedCount, 1)

            await host.close()
        }
    }

    func testAVPlayerEngineUnsupportedFormatErrorMapping() {
        let osErr = NSError(domain: NSOSStatusErrorDomain, code: -12939, userInfo: nil)
        let avErr = NSError(
            domain: AVFoundationErrorDomain,
            code: -11850,
            userInfo: [NSUnderlyingErrorKey: osErr]
        )
        XCTAssertEqual(
            AVPlayerEngine.mapError(avErr),
            "This stream format needs the MPV engine (not available yet)"
        )
        let otherErr = NSError(
            domain: NSURLErrorDomain,
            code: NSURLErrorTimedOut,
            userInfo: [NSLocalizedDescriptionKey: "The request timed out."]
        )
        XCTAssertEqual(AVPlayerEngine.mapError(otherErr), "The request timed out.")
    }
}
