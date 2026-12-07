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
import com.convx.music.catalog.CatalogId
import com.convx.music.library.PlaylistRepository
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.flowOn
import kotlinx.coroutines.flow.map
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
    if (path.startsWith("file:", ignoreCase = true) || uri?.scheme == null) {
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
        repository.observePlaylistCoverArt(id).map { it.asSequence().mapNotNull(::desktopLocalArtworkUri).playlistCoverTiles() }
            .flowOn(Dispatchers.IO).distinctUntilChanged()
    }
        .collectAsState(emptyList())
    PlaylistCover(tiles, rememberPlaylistCover(localPlaylistCoverId(id)), fallback, modifier, RoundedCornerShape(8.dp))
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
        DesktopArtwork(path?.let(::desktopLocalArtworkUri), Modifier.fillMaxSize())
    }
}
