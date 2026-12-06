package com.convx.music.client.desktop

import com.convx.music.catalog.CatalogId
import com.convx.music.playback.PlaybackSnapshot
import kotlinx.serialization.Serializable
import java.time.DayOfWeek
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.temporal.TemporalAdjusters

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

internal enum class DesktopListeningPeriod(val label: String) {
    ALL_TIME("All time"), WEEK("This week"), MONTH("This month"), YEAR("This year");

    fun startingOn(day: LocalDate): LocalDate = when (this) {
        ALL_TIME -> LocalDate.MIN
        WEEK -> day.with(TemporalAdjusters.previousOrSame(DayOfWeek.MONDAY))
        MONTH -> day.withDayOfMonth(1)
        YEAR -> day.withDayOfYear(1)
    }
}

@Serializable
internal data class DesktopDailyListening(val id: CatalogId, val plays: Int = 0, val millis: Long = 0L)

internal fun DesktopMediaIndex.addDailyListening(day: LocalDate, id: CatalogId, plays: Int = 0, millis: Long = 0L): DesktopMediaIndex {
    val date = day.toString()
    val rows = listeningDays[date].orEmpty()
    val previous = rows.firstOrNull { it.id == id } ?: DesktopDailyListening(id)
    val updated = previous.copy(plays = previous.plays + plays, millis = previous.millis + millis)
    // shortcut: retain the daily data needed by current calendar periods; keep all-time counters separately.
    val cutoff = day.minusYears(1).toString()
    return copy(listeningDays = listeningDays.filterKeys { it >= cutoff } +
        (date to (rows.filterNot { it.id == id } + updated)))
}

internal fun DesktopMediaIndex.addListeningInterval(id: CatalogId, millis: Long, endedAt: Long, zone: ZoneId): DesktopMediaIndex {
    var result = this
    var start = endedAt - millis
    while (start < endedAt) {
        val day = Instant.ofEpochMilli(start).atZone(zone).toLocalDate()
        val midnight = day.plusDays(1).atStartOfDay(zone).toInstant().toEpochMilli()
        val end = minOf(endedAt, midnight)
        result = result.addDailyListening(day, id, millis = end - start)
        start = end
    }
    return result
}

internal fun historyTimestamp(millis: Long): String = DateTimeFormatter.ofPattern("yyyy-MM-dd HH:mm")
    .withZone(ZoneId.systemDefault()).format(Instant.ofEpochMilli(millis))

internal fun DesktopMediaIndex.listeningStats(
    period: DesktopListeningPeriod = DesktopListeningPeriod.ALL_TIME,
    today: LocalDate = LocalDate.now(),
): DesktopListeningStats {
    val eligible = if (period == DesktopListeningPeriod.ALL_TIME) tracks else {
        val range = period.startingOn(today).toString()..today.toString()
        val totals = mutableMapOf<CatalogId, DesktopDailyListening>()
        listeningDays.filterKeys { it in range }.values.forEach { rows ->
            rows.forEach { row ->
                val previous = totals[row.id]
                totals[row.id] = if (previous == null) row
                else row.copy(plays = previous.plays + row.plays, millis = previous.millis + row.millis)
            }
        }
        tracks.mapNotNull { track ->
            totals[track.playbackCatalogId()]?.let { track.copy(playCount = it.plays, listenedMillis = it.millis) }
        }
    }
    val ranked = eligible.filter { it.playCount > 0 || it.listenedMillis > 0 }.distinctBy(DesktopLibraryTrack::playbackCatalogId)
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
