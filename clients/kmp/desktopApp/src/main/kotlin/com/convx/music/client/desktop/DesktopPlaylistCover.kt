package com.convx.music.client.desktop

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.unit.dp
import com.convx.music.catalog.CatalogEntry
import com.convx.music.catalog.CatalogId
import com.convx.music.catalog.CatalogResult
import com.convx.music.catalog.MusicCatalogRepository
import com.convx.music.catalog.presentation.RemoteArtwork
import com.convx.music.library.PlaylistRepository
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.flowOn
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withPermit
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import org.koin.compose.koinInject
import java.io.File
import java.net.URI
import java.security.MessageDigest

internal fun localPlaylistCoverId(id: String) = CatalogId("local", id)

internal fun CatalogId.playlistCoverKey() = "$providerId\u0000$value"

internal val playlistCoverFormats = listOf("png", "jpg", "jpeg", "gif", "bmp")

internal fun Sequence<String?>.playlistCoverTiles(): List<String> =
    filterNotNull().filter(String::isNotBlank).distinct().distinctBy(::coverIdentity).take(4).toList()

private fun coverIdentity(path: String): String {
    val uri = runCatching { URI(path) }.getOrNull()
    val host = uri?.host?.lowercase().orEmpty()
    if (host.endsWith(".googleusercontent.com") || host == "yt3.ggpht.com") {
        return "$host${uri?.path.orEmpty().replace(googleRendition, "")}"
    }
    if (host == "i.ytimg.com" || host == "img.youtube.com") {
        videoRendition.matchEntire(uri?.path.orEmpty())?.let { return "youtube:${it.groupValues[1]}" }
    }
    if (path.startsWith("file:", ignoreCase = true) || host.isEmpty() && uri?.scheme == null) {
        return runCatching {
            val file = if (uri?.scheme.equals("file", ignoreCase = true)) File(uri) else File(path)
            if (!file.isFile || file.length() !in 1..8L * 1024 * 1024) return@runCatching path
            val digest = MessageDigest.getInstance("SHA-256")
            file.inputStream().buffered().use { input ->
                val buffer = ByteArray(8192)
                var count = input.read(buffer)
                while (count > 0) {
                    digest.update(buffer, 0, count)
                    count = input.read(buffer)
                }
            }
            "image:${digest.digest().joinToString("") { "%02x".format(it) }}"
        }.getOrDefault(path)
    }
    return path
}

private val googleRendition = Regex("=(?:w\\d+-h\\d+|s\\d+)[^/]*$")
private val videoRendition = Regex("/vi(?:_webp)?/([^/]+)/(?:maxresdefault|sddefault|hqdefault|mqdefault|default)\\.(?:jpg|webp)")

/** Only visible catalog cards request tracks; the sidebar reuses their previews. */
internal class DesktopPlaylistPreviews(private val catalog: MusicCatalogRepository) {
    private val requests = Semaphore(2)
    private val mutable = MutableStateFlow<Map<CatalogId, List<String>>>(emptyMap())
    val artwork = mutable.asStateFlow()

    fun rememberArtwork(id: CatalogId, urls: List<String>) {
        mutable.update { current -> ((current - id) + (id to urls)).entries.toList().takeLast(128).associate { it.toPair() } }
    }

    suspend fun load(id: CatalogId, refresh: Boolean = false) = requests.withPermit {
        if (!refresh && id in artwork.value) return@withPermit
        val result = try {
            withTimeoutOrNull(12_000) { withContext(Dispatchers.IO) { readTiles(id) } }
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            null
        }
        if (result != null && (refresh || id !in artwork.value)) {
            rememberArtwork(id, result)
        }
    }

    private suspend fun readTiles(id: CatalogId): List<String>? {
        val first = (catalog.playlist(id) as? CatalogResult.Success)?.value ?: return null
        var tiles = first.tracks.asSequence().map { it.artworkUrls.firstOrNull() }.playlistCoverTiles()
        var token = first.continuationToken
        val seen = mutableSetOf<String>()
        while (tiles.size < 4 && token != null && seen.add(token)) {
            val next = (catalog.playlistContinuation(id, token) as? CatalogResult.Success)?.value ?: break
            tiles = (tiles.asSequence() + next.tracks.asSequence().map { it.artworkUrls.firstOrNull() }).playlistCoverTiles()
            token = next.continuationToken
        }
        return tiles
    }
}

@Composable
internal fun rememberPlaylistCover(id: CatalogId): String? {
    val media: DesktopMediaLibrary = koinInject()
    val name by remember(media, id) {
        media.state.map { it.index.playlistCovers[id.playlistCoverKey()] }.distinctUntilChanged()
    }.collectAsState(null)
    return remember(name) { media.playlistCoverFile(name)?.toURI()?.toString() }
}

@Composable
internal fun DesktopLocalPlaylistCover(id: String, modifier: Modifier, fallback: String? = null) {
    val repository: PlaylistRepository = koinInject()
    val tiles by remember(repository, id) {
        repository.observePlaylistCoverArt(id).map { it.asSequence().playlistCoverTiles() }
            .flowOn(Dispatchers.IO).distinctUntilChanged()
    }
        .collectAsState(emptyList())
    PlaylistCover(tiles, rememberPlaylistCover(localPlaylistCoverId(id)), fallback, modifier, RoundedCornerShape(8.dp))
}

@Composable
internal fun DesktopCatalogPlaylistCover(
    entry: CatalogEntry.Playlist,
    modifier: Modifier,
    shape: Shape = RoundedCornerShape(8.dp),
    trackArt: List<String>? = null,
    trackArtComplete: Boolean = false,
    loadPreview: Boolean = false,
) {
    val previews: DesktopPlaylistPreviews = koinInject()
    val custom = rememberPlaylistCover(entry.id)
    val cached by remember(previews, entry.id) {
        previews.artwork.map { it[entry.id].orEmpty() }.distinctUntilChanged()
    }.collectAsState(emptyList())
    val hasCover = trackArt != null && (trackArtComplete || trackArt.size >= 4)
    LaunchedEffect(entry.id, trackArt, hasCover, loadPreview, custom) {
        if (hasCover) previews.rememberArtwork(entry.id, trackArt.orEmpty())
        else if ((loadPreview || trackArt != null) && custom == null) previews.load(entry.id)
    }
    val tiles = if (hasCover) trackArt.orEmpty() else cached.ifEmpty { trackArt.orEmpty() }
    PlaylistCover(tiles, custom, entry.artworkUrls.firstOrNull(), modifier, shape)
}

@Composable
private fun PlaylistCover(tiles: List<String>, custom: String?, fallback: String?, modifier: Modifier, shape: Shape) {
    Box(modifier.clip(shape).background(DesktopSurface), contentAlignment = Alignment.Center) {
        if (custom != null || tiles.size < 2) {
            CoverTile(custom ?: tiles.firstOrNull() ?: fallback, Modifier.fillMaxSize())
        } else {
            Column(Modifier.fillMaxSize()) {
                repeat(2) { row ->
                    Row(Modifier.fillMaxWidth().weight(1f)) {
                        repeat(2) { column ->
                            CoverTile(tiles.getOrNull(row * 2 + column), Modifier.weight(1f).fillMaxHeight())
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun CoverTile(path: String?, modifier: Modifier) {
    BoxWithConstraints(modifier.clip(RectangleShape), contentAlignment = Alignment.Center) {
        val glyph = minOf(24.dp, maxWidth / 2, maxHeight / 2)
        DesktopGlyph(DesktopGlyphKind.MUSIC_NOTE, DesktopMuted.copy(alpha = .35f), glyph)
        RemoteArtwork(path?.let(::desktopArtworkUri), Modifier.fillMaxSize())
    }
}
