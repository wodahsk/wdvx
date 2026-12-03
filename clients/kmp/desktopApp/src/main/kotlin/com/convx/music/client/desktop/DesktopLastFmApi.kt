package com.convx.music.client.desktop

import kotlinx.coroutines.future.await
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import java.io.IOException
import java.net.URI
import java.net.URLEncoder
import java.net.http.HttpClient
import java.net.http.HttpRequest
import java.net.http.HttpResponse
import java.nio.charset.StandardCharsets.UTF_8
import java.security.MessageDigest
import java.time.Duration
import java.util.HexFormat

@Serializable
internal class LastFmCredentials(val apiKey: String, val secret: String)

@Serializable
internal class LastFmConnection(
    val credentials: LastFmCredentials,
    val username: String,
    val sessionKey: String,
)

internal class LastFmApiException(val code: Int) : IOException(
    when (code) {
        9 -> "Last.fm authorization expired. Disconnect and connect again."
        10, 13, 26 -> "Last.fm did not accept the API key or shared secret."
        14 -> "Approve access in your browser, then finish connecting."
        15 -> "The Last.fm approval expired. Start the connection again."
        else -> "Last.fm could not complete the request (error $code)."
    },
)

internal class DesktopLastFmApi(private val endpoint: URI = URI("https://ws.audioscrobbler.com/2.0/")) {
    private val client = HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(8)).build()

    fun close() = client.shutdownNow()

    suspend fun requestToken(credentials: LastFmCredentials): String =
        request("auth.getToken", credentials).requiredString("token")

    fun authorizationUrl(credentials: LastFmCredentials, token: String): String =
        "https://www.last.fm/api/auth/?" + form(mapOf("api_key" to credentials.apiKey, "token" to token))

    suspend fun connect(credentials: LastFmCredentials, token: String): LastFmConnection {
        val session = request("auth.getSession", credentials, mapOf("token" to token))["session"] as? JsonObject
            ?: throw IOException("Last.fm did not return a session.")
        return LastFmConnection(credentials, session.requiredString("name"), session.requiredString("key"))
    }

    suspend fun send(connection: LastFmConnection, update: LastFmPlaybackUpdate) {
        val response = request(
            method = if (update.scrobble) "track.scrobble" else "track.updateNowPlaying",
            credentials = connection.credentials,
            fields = buildMap {
                put("sk", connection.sessionKey)
                put("artist", update.artist)
                put("track", update.title)
                update.durationSeconds?.let { put("duration", it.toString()) }
                if (update.scrobble) put("timestamp", update.startedAtSeconds.toString())
            },
            write = true,
        )
        if (update.scrobble) {
            val counts = (response["scrobbles"] as? JsonObject)?.get("@attr") as? JsonObject
            if (counts?.get("accepted")?.jsonPrimitive?.intOrNull != 1) {
                throw IOException("Last.fm did not accept this track for your history.")
            }
        } else {
            val result = response["nowplaying"] as? JsonObject
                ?: throw IOException("Last.fm did not confirm Now Playing.")
            val ignored = result["ignoredMessage"] as? JsonObject
            if ((ignored?.get("code")?.jsonPrimitive?.intOrNull ?: 0) != 0) {
                throw IOException("Last.fm ignored the Now Playing update for this track.")
            }
        }
    }

    private suspend fun request(
        method: String,
        credentials: LastFmCredentials,
        fields: Map<String, String> = emptyMap(),
        write: Boolean = false,
    ): JsonObject {
        val parameters = fields + mapOf("method" to method, "api_key" to credentials.apiKey)
        // Last.fm signs sorted, unescaped parameters before adding the response format.
        val signed = parameters.toSortedMap().entries.joinToString("") { it.key + it.value } + credentials.secret
        val signature = HexFormat.of().formatHex(MessageDigest.getInstance("MD5").digest(signed.toByteArray(UTF_8)))
        val body = form(parameters + mapOf("api_sig" to signature, "format" to "json"))
        val builder = HttpRequest.newBuilder(if (write) endpoint else URI("$endpoint?$body"))
            .timeout(Duration.ofSeconds(15))
            .header("User-Agent", "$DESKTOP_APP_NAME (https://github.com/cosmictaserdev-creator/Convx)")
        if (write) builder.header("Content-Type", "application/x-www-form-urlencoded")
            .POST(HttpRequest.BodyPublishers.ofString(body, UTF_8))

        val response = client.sendAsync(builder.build(), HttpResponse.BodyHandlers.ofString(UTF_8)).await()
        val result = runCatching { Json.parseToJsonElement(response.body()).jsonObject }.getOrNull()
        result?.get("error")?.jsonPrimitive?.intOrNull?.let { throw LastFmApiException(it) }
        if (response.statusCode() !in 200..299 || result == null) {
            throw IOException("Last.fm did not respond successfully (HTTP ${response.statusCode()}).")
        }
        return result
    }

    private fun form(fields: Map<String, String>): String =
        fields.entries.joinToString("&") { (key, value) ->
            "${URLEncoder.encode(key, UTF_8)}=${URLEncoder.encode(value, UTF_8)}"
        }

    private fun JsonObject.requiredString(key: String): String =
        get(key)?.jsonPrimitive?.contentOrNull?.takeIf(String::isNotBlank)
            ?: throw IOException("Last.fm returned an incomplete authorization response.")
}
