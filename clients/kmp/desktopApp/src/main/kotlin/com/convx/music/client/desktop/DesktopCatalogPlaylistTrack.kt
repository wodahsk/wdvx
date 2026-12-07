package com.convx.music.client.desktop

import com.convx.music.catalog.CatalogAlbumReference
import com.convx.music.catalog.CatalogArtist
import com.convx.music.catalog.CatalogEntry
import com.convx.music.catalog.CatalogId
import com.convx.music.library.PlaylistSyncAlbum
import com.convx.music.library.PlaylistSyncArtist
import com.convx.music.library.PlaylistSyncTrack
import com.convx.music.library.PlaylistTrack
import com.convx.music.playback.PlaybackAlbum
import com.convx.music.playback.PlaybackRequestTrack
import com.convx.music.playback.PlaybackTrackSnapshot
import java.net.URLDecoder
import java.net.URLEncoder
import java.nio.charset.StandardCharsets.UTF_8

internal const val CATALOG_TRACK_PREFIX = "catalog:"

internal fun PlaybackRequestTrack.catalogId() = CatalogId(providerId, id)

internal fun CatalogAlbumReference.playbackAlbum(provider: String): PlaybackAlbum? =
    title.trim().takeIf(String::isNotEmpty)?.let { PlaybackAlbum(it, id?.takeIf { key -> key.providerId == provider }?.value) }

internal fun CatalogEntry.Track.playbackRequest() = PlaybackRequestTrack(
    id.providerId, id.value, title, artists.map { it.name }, durationMillis, artworkUrls.firstOrNull(),
    album = album?.playbackAlbum(id.providerId),
)

internal fun PlaybackTrackSnapshot.playbackRequest(durationMillis: Long?) =
    PlaybackRequestTrack(providerId, id, title, artists, durationMillis, artworkUrl, album = album)

internal fun PlaybackRequestTrack.catalogTrack(album: String? = null) = CatalogEntry.Track(
    id = catalogId(),
    title = title,
    artworkUrls = listOfNotNull(artworkUrl),
    artists = artists.map { CatalogArtist(null, it) },
    album = (this.album ?: album?.let(::PlaybackAlbum))?.let { value ->
        CatalogAlbumReference(value.id?.let { CatalogId(providerId, it) }, value.title)
    },
    durationMillis = durationMs,
    isExplicit = false,
    isVideo = false,
    isPlayable = true,
)

internal fun CatalogEntry.Track.toLocalSong(favourite: Boolean = false) = DesktopLocalSong(
    libraryId = "$CATALOG_TRACK_PREFIX${URLEncoder.encode(id.providerId, UTF_8)}:${id.value}",
    track = playbackRequest(),
    album = album?.title,
    favorite = favourite,
)

internal fun DesktopLocalSong.catalogPlaylistRecord(): PlaylistSyncTrack? {
    if (!libraryId.startsWith(CATALOG_TRACK_PREFIX)) return null
    return PlaylistSyncTrack(
        id = libraryId,
        title = track.title,
        artists = track.artists.map { PlaylistSyncArtist(null, it) },
        durationSeconds = track.durationMs?.div(1_000)?.toInt(),
        thumbnailUrl = track.artworkUrl,
        album = album?.let { PlaylistSyncAlbum(libraryId, it) },
        setVideoId = null,
        musicVideoType = null,
        isExplicit = false,
        libraryAddToken = null,
        libraryRemoveToken = null,
        isPodcastEpisode = false,
    )
}

internal fun PlaylistTrack.toCatalogLocalSong(favourites: Set<CatalogId>): DesktopLocalSong? {
    if (!songId.startsWith(CATALOG_TRACK_PREFIX)) return null
    val parts = songId.removePrefix(CATALOG_TRACK_PREFIX).split(':', limit = 2)
    if (parts.size != 2 || parts.any(String::isBlank)) return null
    val provider = try { URLDecoder.decode(parts[0], UTF_8) } catch (_: IllegalArgumentException) { return null }
    val request = PlaybackRequestTrack(provider, parts[1], title, artistNames, durationMillis, thumbnailUrl,
        album = albumTitle?.let(::PlaybackAlbum))
    return DesktopLocalSong(songId, request, albumTitle, request.catalogId() in favourites)
}
