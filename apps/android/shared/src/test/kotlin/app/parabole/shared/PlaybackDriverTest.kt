package app.parabole.shared

import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.parabole_ffi.PlayRequestItem
import uniffi.parabole_ffi.PlayerState
import uniffi.parabole_ffi.TickReport
import uniffi.parabole_ffi.TrackKindItem
import java.util.concurrent.CopyOnWriteArrayList

/** Titles only: request URLs carry credentials and never go into test output. */
class FakePort : PlayerPort {
    val opened = CopyOnWriteArrayList<String>()
    @Volatile var next: TickReport? = null
    override fun open(request: PlayRequestItem) { opened.add(request.title) }
    override fun selectTrack(kind: TrackKindItem, id: Long?) = Unit
    override fun report(): TickReport? = next
}

private fun rep(state: PlayerState, pos: Double = 5.0, dur: Double? = null) = TickReport(pos, dur, state, null)

class PlaybackDriverTest {
    private fun driver(t: TestCore, port: FakePort, neighbor: (Long, Int) -> Long? = { _, _ -> null }) =
        PlaybackDriver(t.repo, port, t.mainScope, neighbor, tickMs = 50, zapPollMs = 100)

    @Test
    fun liveSessionOpensAndKeepsPlaying() {
        TestCore().use { t ->
            val src = t.addFixtureSource()
            val port = FakePort()
            val d = driver(t, port)
            d.start(t.liveIds(src)[0])
            val ui = d.ui.awaitFirst { it.status == PlayStatus.ACTIVE }
            assertEquals("Channel 1", ui.title)
            assertTrue(ui.isLive)
            assertEquals(listOf("Channel 1"), port.opened.toList())
            port.next = rep(PlayerState.Loading)
            Thread.sleep(200)
            port.next = rep(PlayerState.Playing)
            Thread.sleep(300)
            assertEquals(PlayStatus.ACTIVE, d.ui.value.status)
            runBlocking { d.release() }
        }
    }

    @Test
    fun movieEndedStopsThePlayback() {
        TestCore().use { t ->
            val src = t.addFixtureSource()
            val port = FakePort()
            val d = driver(t, port)
            d.start(t.movieId(src))
            val ui = d.ui.awaitFirst { it.status == PlayStatus.ACTIVE }
            assertEquals(false, ui.isLive)
            port.next = rep(PlayerState.Playing, 10.0, 100.0)
            d.progress.awaitFirst { it.positionS == 10.0 && it.durationS == 100.0 }
            port.next = rep(PlayerState.Ended, 100.0, 100.0)
            d.ui.awaitFirst { it.status == PlayStatus.ENDED }
            runBlocking { d.release() }
        }
    }

    @Test
    fun channelStepFollowsTheCoreListOrTheShellList() {
        TestCore().use { t ->
            val src = t.addFixtureSource()
            val ids = t.liveIds(src)
            val port = FakePort()
            val d = driver(t, port)
            d.start(ids[0])
            d.ui.awaitFirst { it.title == "Channel 1" }
            d.channelStep(1)
            d.ui.awaitFirst { it.title == "Channel 2" }
            val shell = driver(t, FakePort()) { _, _ -> ids[9] }
            shell.start(ids[0])
            shell.ui.awaitFirst { it.title == "Channel 1" }
            shell.channelStep(1)
            shell.ui.awaitFirst { it.title == "Channel 10" }
            runBlocking { d.release(); shell.release() }
        }
    }

    @Test
    fun zapDigitsAreBufferedThenJump() {
        TestCore().use { t ->
            val src = t.addFixtureSource()
            val port = FakePort()
            val d = driver(t, port)
            d.start(t.liveIds(src)[0])
            d.ui.awaitFirst { it.status == PlayStatus.ACTIVE }
            d.zapDigit(2)
            d.zapDigit(5)
            val pending = d.ui.awaitFirst { it.zapDigits == "25" }
            assertNotNull(pending.zapDigits)
            d.ui.awaitFirst(20_000) { it.title == "Channel 25" }
            d.ui.awaitFirst { it.zapDigits == null }
            runBlocking { d.release() }
        }
    }

    @Test
    fun zapCommitJumpsAtOnce() {
        TestCore().use { t ->
            val src = t.addFixtureSource()
            val d = driver(t, FakePort())
            d.start(t.liveIds(src)[0])
            d.ui.awaitFirst { it.status == PlayStatus.ACTIVE }
            d.zapDigit(7)
            d.ui.awaitFirst { it.zapDigits == "7" }
            d.zapCommit()
            d.ui.awaitFirst { it.title == "Channel 7" }
            runBlocking { d.release() }
        }
    }

    @Test
    fun releaseIsIdempotentAndCoreClosesAfterwards() {
        TestCore().use { t ->
            val src = t.addFixtureSource()
            val d = driver(t, FakePort())
            d.start(t.liveIds(src)[0])
            d.ui.awaitFirst { it.status == PlayStatus.ACTIVE }
            runBlocking { d.release(); d.release() }
            assertEquals(PlayStatus.ENDED, d.ui.value.status)
            t.core.shutdown()
            t.core.shutdown()
        }
    }

    @Test
    fun playFailureOfUnknownStreamSurfacesAsFailed() {
        TestCore().use { t ->
            t.addFixtureSource()
            val d = driver(t, FakePort())
            d.start(999_999)
            d.ui.awaitFirst { it.status == PlayStatus.FAILED }
        }
    }
}
