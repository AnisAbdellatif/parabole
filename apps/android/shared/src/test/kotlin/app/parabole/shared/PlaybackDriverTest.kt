package app.parabole.shared

import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Job
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.onCompletion
import kotlinx.coroutines.flow.onSubscription
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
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
    private fun driver(t: TestCore, port: FakePort, neighbor: suspend (Long, Int) -> Long? = { _, _ -> null }) =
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
            runBlocking { d.release() }
            val shell = driver(t, FakePort()) { _, _ -> ids[9] }
            shell.start(ids[0])
            shell.ui.awaitFirst { it.title == "Channel 1" }
            shell.channelStep(1)
            shell.ui.awaitFirst { it.title == "Channel 10" }
            runBlocking { shell.release() }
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
    fun releaseSavesPositionAndUnsubscribesBeforeAnotherDriverPlays() {
        TestCore().use { t ->
            val src = t.addFixtureSource()
            val movie = t.movieId(src)
            val subscribers = MutableStateFlow(0)
            val events = t.bus.events.onSubscription { subscribers.update { it + 1 } }
                .onCompletion { subscribers.update { it - 1 } }
            val repo = CoreRepository({ t.core }, events)
            val first = FakePort()
            val second = FakePort()
            val d = PlaybackDriver(repo, first, t.mainScope, tickMs = 60_000)
            assertEquals(1, subscribers.value)
            first.next = rep(PlayerState.Playing, 42.0, 100.0)
            val main = t.mainScope.coroutineContext.minusKey(Job)
            runBlocking(main) { d.start(movie) }
            d.ui.awaitFirst { it.status == PlayStatus.ACTIVE }
            runBlocking(main) { d.tickNow() }
            d.progress.awaitFirst { it.positionS == 42.0 }

            runBlocking(main) {
                val close = launch(start = CoroutineStart.UNDISPATCHED) {
                    coroutineContext.cancel()
                    d.release()
                }
                // Match finishing the activity while the close continuation still needs Main.
                runBlocking { d.release() }
                close.join()
                assertEquals(0, subscribers.value)
            }
            assertEquals(PlayStatus.ENDED, d.ui.value.status)
            t.waitFor { t.core.continueWatching(10).any { it.id == movie && it.progress == 0.42f } }

            val next = PlaybackDriver(repo, second, t.mainScope)
            assertEquals(1, subscribers.value)
            runBlocking(main) { next.start(t.liveIds(src)[0]) }
            t.waitFor { second.opened.isNotEmpty() }
            assertEquals(listOf("Channel 1"), second.opened.toList())
            assertEquals(listOf("Film One"), first.opened.toList())
            runBlocking(main) { next.release() }
            assertEquals(0, subscribers.value)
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
