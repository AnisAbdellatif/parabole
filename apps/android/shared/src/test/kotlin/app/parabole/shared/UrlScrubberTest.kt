package app.parabole.shared

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.random.Random

class UrlScrubberTest {
    private val alphabet = "abcdefghijklmnopqrstuvwxyz0123456789"
    private fun word(r: Random) = "Zq" + (1..r.nextInt(6, 14)).map { alphabet[r.nextInt(alphabet.length)] }.joinToString("")

    @Test fun randomCredentialsNeverSurviveInAnyShape() {
        val r = Random(42)
        repeat(500) {
            val user = word(r)
            val pass = word(r)
            val host = word(r) + ".example"
            val shapes = listOf(
                "opening http://$user:$pass@$host:8080/live/1.ts failed",
                "GET https://$host/get.php?username=$user&password=$pass&type=m3u",
                "Opening /live/$user/$pass/1.ts",
                "connect to $user:$pass@$host refused",
                "HTTP 403 for http://$host/movie/$user/$pass/9.mkv?token=$pass",
                "retry password=$pass user=$user",
            )
            for (line in shapes) {
                val out = scrubUrls(line)
                assertFalse("leak in: $out", pass in out || user in out)
            }
        }
    }

    @Test fun schemeUrlsAreRemovedEntirely() {
        assertEquals("error <url>", scrubUrls("error http://a.b/c?d=e"))
        assertEquals("x <url> y <url>", scrubUrls("x rtsp://h/p y udp://@239.0.0.1:1234").replace("<url> y <url>", "<url> y <url>"))
    }

    @Test fun plainTextIsKept() {
        assertEquals("Failed to open codec", scrubUrls("Failed to open codec"))
    }

    @Test fun nativeLogLinesAreScrubbedTruncatedAndLevelFiltered() {
        val line = NativeLog.line("mpv/ffmpeg", "tcp: Failed to resolve hostname http://u:p@h/x " + "z".repeat(500))
        assertFalse("http" in line || "u:p" in line)
        assertTrue(line.length < 260)
        assertTrue(NativeLog.mpvEnabled(10) && NativeLog.mpvEnabled(30))
        assertFalse(NativeLog.mpvEnabled(40) || NativeLog.mpvEnabled(0))
    }

    @Test fun onlyNetworkSchemesReachEngines() {
        assertTrue(isStreamUrl("http://h/live/1.ts") && isStreamUrl("HTTPS://h/x.m3u8") && isStreamUrl("rtsp://h/x"))
        assertFalse(isStreamUrl("file:///data/data/app/databases/x") || isStreamUrl("content://media/1") || isStreamUrl("asset:///x") || isStreamUrl("") || isStreamUrl("http://"))
    }

    @Test fun engineErrorMessagesNeverLeakCredentials() {
        val raw = "ERROR_CODE_IO for http://user:p4ss@host.example:8080/live/user/p4ss/1.ts"
        val shown = friendlyError(raw)
        assertFalse("p4ss" in shown || "host" in shown || "http" in shown)
        assertFalse("p4ss" in scrubUrls(raw))
    }
}
