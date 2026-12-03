package com.convx.music.client.desktop

import com.convx.music.account.SecureSessionStore
import com.convx.music.playback.PlaybackPhase
import com.convx.music.playback.PlaybackSnapshot
import com.convx.music.playback.PlaybackTrackSnapshot
import com.sun.net.httpserver.HttpServer
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import kotlinx.coroutines.withTimeoutOrNull
import org.junit.Test
import java.net.InetSocketAddress
import java.net.URI
import java.net.URLDecoder
import java.nio.charset.StandardCharsets.UTF_8
import java.security.MessageDigest
import java.util.HexFormat
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

class DesktopLastFmTest {
    @Test
    fun authorizesInBrowserAndSharesOnlyUntilDisconnected() = runBlocking {
        val approved = AtomicBoolean(false)
        val requests = Channel<Request>(Channel.UNLIMITED)
        val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
        server.createContext("/2.0/") { exchange ->
            exchange.use {
                val raw = if (exchange.requestMethod == "GET") exchange.requestURI.rawQuery
                    else exchange.requestBody.readAllBytes().toString(UTF_8)
                val fields = parseForm(raw)
                requests.trySend(Request(exchange.requestMethod, fields))
                val (status, response) = when (fields["method"]) {
                    "auth.getToken" -> 200 to """{"token":"approval+token"}"""
                    "auth.getSession" -> if (approved.get()) 200 to """{"session":{"name":"listener","key":"session-key"}}"""
                        else 403 to """{"error":14,"message":"Not authorized"}"""
                    "track.updateNowPlaying" -> 200 to """{"nowplaying":{"ignoredMessage":{"code":"0"}}}"""
                    "track.scrobble" -> 200 to """{"scrobbles":{"@attr":{"accepted":1,"ignored":0}}}"""
                    else -> 400 to """{"error":3}"""
                }
                val bytes = response.toByteArray(UTF_8)
                exchange.sendResponseHeaders(status, bytes.size.toLong())
                exchange.responseBody.write(bytes)
            }
        }
        server.start()
        val playback = MutableStateFlow(PlaybackSnapshot.EMPTY)
        val store = MemorySessionStore()
        val api = DesktopLastFmApi(URI("http://127.0.0.1:${server.address.port}/2.0/"))
        val service = DesktopLastFm(playback, store, api)
        try {
            withTimeout(10_000) {
                service.state.first { !it.busy }
                val opened = CompletableDeferred<String>()
                service.begin("test-key", "test-secret") { opened.complete(it) }
                val url = URI(opened.await())
                assertEquals("www.last.fm", url.host)
                assertEquals("approval+token", parseForm(url.rawQuery)["token"])
                assertEquals("GET", requests.receive().verb)
                service.state.first { it.awaitingApproval && !it.busy }
                assertNull(store.read())

                service.finish()
                assertEquals("auth.getSession", requests.receive().fields["method"])
                service.state.first { !it.busy && it.message?.contains("Approve") == true }
                assertNull(store.read())

                approved.set(true)
                service.finish()
                val authorization = requests.receive()
                assertEquals("GET", authorization.verb)
                assertEquals("approval+token", authorization.fields["token"])
                assertEquals("listener", service.state.first { !it.busy && it.username != null }.username)
                assertNotNull(store.read())

                playback.value = PlaybackSnapshot.EMPTY.copy(
                    track = PlaybackTrackSnapshot("track", "Jóga & live", listOf("Björk")),
                    phase = PlaybackPhase.READY,
                    isPlaying = true,
                    durationMs = 180_000,
                    playbackId = 1,
                )
                val playing = requests.receive()
                assertEquals("POST", playing.verb)
                assertEquals("track.updateNowPlaying", playing.fields["method"])
                assertEquals("Jóga & live", playing.fields["track"])
                assertEquals("Björk", playing.fields["artist"])
                val signed = "api_keytest-keyartistBjörkduration180methodtrack.updateNowPlayingsksession-keytrackJóga & livetest-secret"
                assertEquals(
                    HexFormat.of().formatHex(MessageDigest.getInstance("MD5").digest(signed.toByteArray(UTF_8))),
                    playing.fields["api_sig"],
                )
                val account = LastFmConnection(LastFmCredentials("test-key", "test-secret"), "listener", "session-key")
                api.send(account, LastFmPlaybackUpdate("Jóga & live", "Björk", 180L, 1_700_000_000L, scrobble = true))
                val scrobble = requests.receive()
                assertEquals("POST", scrobble.verb)
                assertEquals("track.scrobble", scrobble.fields["method"])
                assertEquals("1700000000", scrobble.fields["timestamp"])
                assertTrue(scrobble.fields.getValue("api_sig").length == 32)

                service.disconnect()
                service.state.first { !it.busy && it.username == null }
                assertNull(store.read())
                playback.value = playback.value.copy(playbackId = 2)
                assertNull(withTimeoutOrNull(250) { requests.receive() })
            }
        } finally {
            service.close()
            server.stop(0)
        }
    }

    private data class Request(val verb: String, val fields: Map<String, String>)

    private class MemorySessionStore : SecureSessionStore {
        private val saved = MutableStateFlow<String?>(null)
        override suspend fun read(): String? = saved.value
        override suspend fun write(value: String) { saved.value = value }
        override suspend fun clear() { saved.value = null }
    }

    private fun parseForm(raw: String): Map<String, String> = raw.split('&').associate { field ->
        val (key, value) = field.split('=', limit = 2)
        URLDecoder.decode(key, UTF_8) to URLDecoder.decode(value, UTF_8)
    }
}
