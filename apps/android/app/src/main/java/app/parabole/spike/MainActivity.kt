package app.parabole.spike

import android.app.Activity
import android.content.Intent
import android.graphics.Color
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.util.Log
import android.view.ViewGroup
import android.widget.LinearLayout
import android.widget.TextView
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.VideoSize
import androidx.media3.exoplayer.DefaultRenderersFactory
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.mediacodec.MediaCodecSelector
import androidx.media3.ui.PlayerView
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.parabole_ffi.EventListener
import uniffi.parabole_ffi.coreVersion
import uniffi.parabole_ffi.dbRoundtrip
import uniffi.parabole_ffi.emitFromThread
import uniffi.parabole_ffi.fetchText
import java.io.File

class MainActivity : Activity() {
    companion object {
        private const val TAG = "SPIKE"
        private const val EXTRA_MEDIA_URL = "media_url"
        private const val EXTRA_MEDIA_LABEL = "media_label"
        private const val TEST_HLS_URL =
            "https://devstreaming-cdn.apple.com/videos/streaming/examples/img_bipbop_adv_example_ts/master.m3u8"
        private const val RUST_FETCH_URL =
            "https://test-streams.mux.dev/x36xhzz/x36xhzz.m3u8"
    }

    private val scope = CoroutineScope(Dispatchers.Main + SupervisorJob())
    private val mainHandler = Handler(Looper.getMainLooper())
    private val events = mutableListOf<String>()

    private lateinit var statusView: TextView
    private lateinit var playerView: PlayerView
    private lateinit var player: ExoPlayer

    private var currentLabel = "default"
    private val statusLines = linkedMapOf<String, String>()

    // Retain listener for the lifetime of the activity while Rust thread runs.
    private val eventListener = object : EventListener {
        override fun onEvent(text: String) {
            mainHandler.post {
                val onMain = Looper.myLooper() == Looper.getMainLooper()
                events.add(text)
                val summary = "mainThread=$onMain count=${events.size} events=${events.joinToString(",")}"
                Log.i(TAG, "emitFromThread=$summary")
                updateStatus("emitFromThread", summary)
            }
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(Color.BLACK)
        }
        statusView = TextView(this).apply {
            setTextColor(Color.WHITE)
            textSize = 12f
            setPadding(24, 24, 24, 16)
        }
        playerView = PlayerView(this).apply {
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                0,
                1f,
            )
        }
        root.addView(statusView)
        root.addView(playerView)
        setContentView(root)

        val isEmulator = Build.FINGERPRINT.contains("generic") ||
            Build.FINGERPRINT.contains("emulator") ||
            Build.HARDWARE.contains("ranchu") ||
            Build.HARDWARE.contains("goldfish")
        val renderersFactory = DefaultRenderersFactory(this).apply {
            setEnableDecoderFallback(true)
            if (isEmulator) {
                setMediaCodecSelector { mimeType, requiresSecureDecoder, requiresTunnelingDecoder ->
                    MediaCodecSelector.DEFAULT
                        .getDecoderInfos(mimeType, requiresSecureDecoder, requiresTunnelingDecoder)
                        .sortedBy { if (it.name.contains("goldfish", ignoreCase = true)) 1 else 0 }
                }
            }
        }
        player = ExoPlayer.Builder(this, renderersFactory).build().apply {
            addListener(object : Player.Listener {
                override fun onPlaybackStateChanged(playbackState: Int) {
                    val stateName = when (playbackState) {
                        Player.STATE_IDLE -> "STATE_IDLE"
                        Player.STATE_BUFFERING -> "STATE_BUFFERING"
                        Player.STATE_READY -> "STATE_READY"
                        Player.STATE_ENDED -> "STATE_ENDED"
                        else -> "STATE_$playbackState"
                    }
                    val size = videoSize
                    val msg = "$stateName videoSize=${size.width}x${size.height} label=$currentLabel"
                    Log.i(TAG, "player state=$msg")
                    updateStatus("player", msg)
                }

                override fun onRenderedFirstFrame() {
                    val size = videoSize
                    val msg = "FIRST_FRAME videoSize=${size.width}x${size.height} label=$currentLabel"
                    Log.i(TAG, "player state=$msg")
                    updateStatus("firstFrame", msg)
                }

                override fun onVideoSizeChanged(videoSize: VideoSize) {
                    Log.i(
                        TAG,
                        "player state=VIDEO_SIZE_CHANGED videoSize=${videoSize.width}x${videoSize.height} label=$currentLabel",
                    )
                }

                override fun onPlayerError(error: PlaybackException) {
                    val msg = "ERROR code=${error.errorCodeName} msg=${error.message} label=$currentLabel"
                    Log.e(TAG, "player state=$msg", error)
                    updateStatus("player", msg)
                }
            })
        }
        playerView.player = player

        runRustChecks()
        playFromIntent(intent)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        playFromIntent(intent)
    }

    private fun runRustChecks() {
        runCatching { coreVersion() }
            .onSuccess { v ->
                Log.i(TAG, "coreVersion=$v")
                updateStatus("coreVersion", v)
            }
            .onFailure { e ->
                Log.e(TAG, "coreVersion=ERROR ${e.message}", e)
                updateStatus("coreVersion", "ERROR: ${e.message}")
            }

        val dbPath = File(filesDir, "spike.db").absolutePath
        runCatching { dbRoundtrip(dbPath) }
            .onSuccess { v ->
                Log.i(TAG, "dbRoundtrip=$v")
                updateStatus("dbRoundtrip", v)
            }
            .onFailure { e ->
                Log.e(TAG, "dbRoundtrip=ERROR ${e.message}", e)
                updateStatus("dbRoundtrip", "ERROR: ${e.message}")
            }

        scope.launch {
            val result = withContext(Dispatchers.IO) {
                runCatching { fetchText(RUST_FETCH_URL) }
            }
            result.onSuccess { text ->
                val compact = text.replace("\r", "").replace("\n", "\\n")
                Log.i(TAG, "fetchText=$compact")
                updateStatus("fetchText", compact.take(80))
            }.onFailure { e ->
                Log.e(TAG, "fetchText=ERROR ${e.message}", e)
                updateStatus("fetchText", "ERROR: ${e.message}")
            }
        }

        events.clear()
        emitFromThread(eventListener, 3u)
    }

    private fun playFromIntent(intent: Intent?) {
        val url = intent?.getStringExtra(EXTRA_MEDIA_URL) ?: TEST_HLS_URL
        currentLabel = intent?.getStringExtra(EXTRA_MEDIA_LABEL) ?: if (url == TEST_HLS_URL) "hls" else "custom"
        updateStatus("media", currentLabel)
        player.setMediaItem(MediaItem.fromUri(url))
        player.playWhenReady = true
        player.prepare()
    }

    private fun updateStatus(key: String, value: String) {
        statusLines[key] = value
        statusView.text = statusLines.entries.joinToString("\n") { (k, v) -> "$k: $v" }
    }

    override fun onDestroy() {
        super.onDestroy()
        scope.cancel()
        player.release()
    }
}
