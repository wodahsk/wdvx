package com.convx.music.client.desktop

import coil3.map.Mapper
import coil3.request.Options
import coil3.compose.AsyncImage
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.ContentScale
import java.io.File
import java.net.URI

/** Decode file URIs before Coil converts them to native Windows paths. */
internal class DesktopFileArtworkMapper : Mapper<String, File> {
    override fun map(data: String, options: Options): File? = desktopArtworkFile(data)
}

internal fun desktopArtworkFile(value: String): File? {
    if (!value.startsWith("file:", ignoreCase = true)) return null
    return try { File(URI(value)) } catch (_: IllegalArgumentException) { null }
}

internal fun desktopLocalArtworkUri(path: String): String? = when {
    path.startsWith("file:", ignoreCase = true) -> path
    "://" in path -> null
    else -> File(path).toURI().toString()
}

@Composable
internal fun DesktopArtwork(url: String?, modifier: Modifier = Modifier) {
    if (!url.isNullOrBlank()) AsyncImage(url, null, modifier, contentScale = ContentScale.Crop)
}
