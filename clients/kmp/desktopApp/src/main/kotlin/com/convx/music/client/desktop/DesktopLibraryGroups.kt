package com.convx.music.client.desktop

import com.convx.music.catalog.CatalogId

internal data class DesktopLocalGroup(
    val route: DesktopLocalRoute,
    val title: String,
    val subtitle: String,
    val artwork: String?,
    val favorite: Boolean,
)

internal fun artistKey(name: String) = name.trim().lowercase()

internal fun customAlbumKey(id: String) = "custom:$id"

internal fun DesktopLibraryTrack.legacyAlbumKey(): String? {
    val title = album ?: albumMetadata()?.title ?: return null
    return "${artists.firstOrNull().orEmpty().lowercase()}\u0000${title.lowercase()}"
}

internal fun DesktopLibraryTrack.catalogAlbumId(): CatalogId? =
    downloadedFrom?.let { from -> from.album?.id?.takeIf(String::isNotBlank)?.let { CatalogId(from.providerId, it) } }

internal fun DesktopLibraryTrack.albumGroupKey(): String? {
    val release = albumMetadata() ?: return null
    catalogAlbumId()?.let { return "catalog\u0000${it.providerId}\u0000${it.value}" }
    val artist = albumArtist?.takeIf(String::isNotBlank) ?: artists.firstOrNull().orEmpty()
    return "${artistKey(artist)}\u0000${release.title.trim().lowercase()}"
}

internal fun List<DesktopLibraryTrack>.albumPlaybackOrder(): List<DesktopLibraryTrack> =
    sortedWith(compareBy<DesktopLibraryTrack> { it.catalogAlbumPosition ?: Int.MAX_VALUE }
        .thenBy { it.discNumber ?: 1 }.thenBy { it.trackNumber ?: Int.MAX_VALUE }
        .thenBy { it.title.lowercase() }.thenBy { it.id })

internal fun DesktopLibraryTrack.albumCredit() = albumArtist?.takeIf(String::isNotBlank)
    ?: artists.joinToString().ifBlank { "Unknown Artist" }

internal fun List<DesktopLibraryTrack>.groupByAlbum() =
    mapNotNull { track -> track.albumGroupKey()?.let { it to track } }.groupBy({ it.first }, { it.second })

internal fun List<DesktopLibraryTrack>.groupByArtist() = flatMap { track ->
    track.artists.map(String::trim).filter(String::isNotBlank).distinctBy(::artistKey).map { it to track }
}.groupBy { artistKey(it.first) }

internal fun DesktopMediaIndex.isAlbumFavorite(key: String, members: List<DesktopLibraryTrack>): Boolean =
    key in favoriteLocalAlbumKeys || members.any { it.legacyAlbumKey() in favoriteLocalAlbumKeys }

internal fun DesktopMediaIndex.albumGroups(): List<DesktopLocalGroup> {
    val files = if (customAlbums.isEmpty()) emptyMap() else customAlbumTracks()
    val custom = customAlbums.map { album ->
        val songs = album.songs.mapNotNull(files::get)
        DesktopLocalGroup(DesktopLocalRoute.CustomAlbum(album.id), album.title, "${songs.size} songs",
            songs.firstNotNullOfOrNull { it.artworkPath }, customAlbumKey(album.id) in favoriteLocalAlbumKeys)
    }
    val automatic = tracks.groupByAlbum().map { (key, members) ->
        val track = members.first()
        DesktopLocalGroup(DesktopLocalRoute.Album(key), requireNotNull(track.albumMetadata()).title, track.albumCredit(),
            members.firstNotNullOfOrNull { it.artworkPath }, isAlbumFavorite(key, members))
    }
    return custom + automatic
}

internal fun DesktopMediaIndex.artistGroups(): List<DesktopLocalGroup> = tracks.groupByArtist().map { (key, entries) ->
    val name = entries.first().first
    DesktopLocalGroup(DesktopLocalRoute.Artist(name), name, "${entries.size} songs",
        entries.firstNotNullOfOrNull { it.second.artworkPath }, key in favoriteArtistKeys)
}

internal fun DesktopLibraryTrack.matchesAlbumSearch(terms: List<String>): Boolean = terms.all { term ->
    title.contains(term, ignoreCase = true) || artists.any { it.contains(term, ignoreCase = true) } ||
        albumArtist?.contains(term, ignoreCase = true) == true || albumMetadata()?.title?.contains(term, ignoreCase = true) == true
}
