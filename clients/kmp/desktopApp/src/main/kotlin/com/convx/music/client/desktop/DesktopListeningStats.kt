package com.convx.music.client.desktop

import com.convx.music.catalog.CatalogId
import com.convx.music.playback.PlaybackSnapshot

internal data class DesktopPlayedTime(val id: CatalogId, val millis: Long)

/** Counts active playback using elapsed time, so seeks and restores do not add listening time. */
internal class DesktopListeningClock {
    private var active: Play? = null

    fun update(snapshot: PlaybackSnapshot, elapsedMillis: Long): DesktopPlayedTime? {
        val id = snapshot.track?.takeIf { snapshot.isPlaying }?.let { CatalogId(it.providerId, it.id) }
        val previous = active
        val continuing = previous != null && previous.id == id && previous.playbackId == snapshot.playbackId
        val saved = previous?.let { play ->
            // shortcut: bound gaps between samples, use the audio clock if the UI stops publishing progress regularly.
            play.unsavedMillis += (elapsedMillis - play.sampleMillis).coerceIn(0L, 2_000L)
            play.sampleMillis = elapsedMillis
            if (continuing && play.unsavedMillis < 15_000L) null else {
                val millis = play.unsavedMillis
                play.unsavedMillis = 0
                if (millis > 0) DesktopPlayedTime(play.id, millis) else null
            }
        }
        if (!continuing) active = id?.let { Play(it, snapshot.playbackId, elapsedMillis) }
        return saved
    }

    private class Play(val id: CatalogId, val playbackId: Long, var sampleMillis: Long, var unsavedMillis: Long = 0)
}

internal data class DesktopChartRow(
    val key: Any,
    val title: String,
    val subtitle: String,
    val plays: Long,
    val listenedMillis: Long,
)

internal data class DesktopListeningStats(
    val songs: List<DesktopChartRow>,
    val artists: List<DesktopChartRow>,
    val albums: List<DesktopChartRow>,
    val plays: Long,
    val listenedMillis: Long,
)

internal fun DesktopMediaIndex.listeningStats(): DesktopListeningStats {
    val ranked = tracks.filter { it.playCount > 0 || it.listenedMillis > 0 }
        .distinctBy(DesktopLibraryTrack::playbackCatalogId)
    val order = compareByDescending<DesktopChartRow> { it.plays }
        .thenByDescending { it.listenedMillis }.thenBy { it.title.lowercase() }

    val songs = ranked.map { track ->
        DesktopChartRow(track.playbackCatalogId(), track.title, track.artists.joinToString(),
            track.playCount.toLong(), track.listenedMillis)
    }
    val artists = ranked.groupByArtist().map { (key, entries) ->
        DesktopChartRow(key, entries.first().first, "${entries.size} songs",
            entries.sumOf { it.second.playCount.toLong() }, entries.sumOf { it.second.listenedMillis })
    }
    val taggedAlbums = ranked.groupByAlbum().map { (key, entries) ->
        val first = entries.first()
        DesktopChartRow(key, requireNotNull(first.albumMetadata()).title, first.albumCredit(),
            entries.sumOf { it.playCount.toLong() }, entries.sumOf { it.listenedMillis })
    }
    val bySong = ranked.associateBy(DesktopLibraryTrack::playbackCatalogId)
    val custom = customAlbums.mapNotNull { album ->
        val members = album.songs.distinct().mapNotNull(bySong::get)
        if (members.isEmpty()) null else DesktopChartRow(customAlbumKey(album.id), album.title, "Custom album",
            members.sumOf { it.playCount.toLong() }, members.sumOf { it.listenedMillis })
    }
    return DesktopListeningStats(songs.sortedWith(order), artists.sortedWith(order), (taggedAlbums + custom).sortedWith(order),
        songs.sumOf { it.plays }, songs.sumOf { it.listenedMillis })
}
