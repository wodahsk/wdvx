package com.convx.music.client.desktop

import com.convx.music.catalog.CatalogId
import com.convx.music.playback.PlaybackAlbum
import com.convx.music.playback.PlaybackRequestTrack
import com.convx.music.playback.PlaybackSnapshot
import com.convx.music.playback.PlaybackTrackSnapshot
import org.junit.Test
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneOffset
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

class DesktopListeningStatsTest {
    @Test
    fun calendarRangesCountOnlyDatedActivityAndSplitListeningAtMidnight() {
        val track = DesktopLibraryTrack("song", "song.wav", "Song", listOf("Artist"), album = "Album",
            playCount = 20, listenedMillis = 600_000)
        val id = track.playbackCatalogId()
        val monday = LocalDate.of(2026, 12, 7)
        val index = DesktopMediaIndex(tracks = listOf(track))
            .addDailyListening(monday.minusDays(1), id, plays = 2)
            .addDailyListening(monday.minusMonths(1), id, plays = 4, millis = 120_000)
            .addDailyListening(monday, id, plays = 1)
            .addListeningInterval(id, 60_000, Instant.parse("2026-12-07T00:00:30Z").toEpochMilli(), ZoneOffset.UTC)

        val week = index.listeningStats(DesktopListeningPeriod.WEEK, monday)
        assertEquals(1L, week.plays)
        assertEquals(30_000L, week.listenedMillis)
        assertEquals(1, week.artists.size)
        assertEquals(1, week.albums.size)
        assertEquals(60_000L, index.listeningStats(DesktopListeningPeriod.MONTH, monday).listenedMillis)
        assertEquals(7L, index.listeningStats(DesktopListeningPeriod.YEAR, monday).plays)
        assertEquals(20L, index.listeningStats().plays)
        assertEquals(600_000L, index.listeningStats().listenedMillis)
    }

    @Test
    fun automaticAlbumUsesDiscAndTrackNumbersRatherThanAdditionOrder() {
        val base = DesktopLibraryTrack("last", "later.wav", "Chapter A", album = "Album", discNumber = 2, trackNumber = 1)
        val tracks = listOf(base, base.copy(id = "second", title = "Chapter B", discNumber = 1, trackNumber = 2),
            base.copy(id = "first", title = "Chapter C", discNumber = 1, trackNumber = 1))
        assertEquals(listOf("first", "second", "last"), tracks.albumPlaybackOrder().map { it.id })
        assertEquals("last", (listOf(base.copy(catalogAlbumPosition = 1)) + tracks.drop(1)).albumPlaybackOrder().first().id)
    }

    @Test
    fun chartsGroupLocalAndDownloadedPlaysWithoutCountingUncachedStreams() {
        val release = PlaybackAlbum("Night Sessions", "release-id")
        val track = DesktopLibraryTrack("one", "one.m4a", "First song", listOf("Artist", "Guest", "artist"),
            playCount = 4, listenedMillis = 72_000,
            downloadedFrom = PlaybackRequestTrack("youtube_music", "one", "First song", listOf("Artist"), album = release))
        val duet = track.copy(id = "two", filePath = "two.m4a", artists = listOf("Guest"), playCount = 1, listenedMillis = 9_000,
            downloadedFrom = track.downloadedFrom?.copy(id = "two"))
        val local = DesktopLibraryTrack("three", "three.wav", "Folder song", listOf("Artist"),
            album = "Local album", playCount = 2)
        val streamed = DesktopRecentPlay(PlaybackRequestTrack("youtube_music", "remote", "Uncached stream", emptyList()), 1L)
        val mix = DesktopCustomAlbum("mix", "My Mix", listOf(track.playbackCatalogId(), local.playbackCatalogId()))
        val index = DesktopMediaIndex(tracks = listOf(track, duet, local), recentPlays = listOf(streamed), customAlbums = listOf(mix),
            favoriteLocalAlbumKeys = setOf("artist\u0000night sessions"))

        val stats = index.listeningStats()
        assertEquals(7L, stats.plays)
        assertEquals(81_000L, stats.listenedMillis)
        assertEquals(3, stats.songs.size)
        assertEquals(listOf("Artist", "Guest"), stats.artists.map { it.title })
        assertEquals(listOf(6L, 5L), stats.artists.map { it.plays })
        assertEquals(5L, stats.albums.single { it.title == "Night Sessions" }.plays)
        assertEquals(6L, stats.albums.single { it.title == "My Mix" }.plays)
        assertTrue(index.albumGroups().single { it.title == "Night Sessions" }.favorite)
        assertTrue(track.matchesAlbumSearch(listOf("first", "guest", "Sessions")))
        assertFalse(local.matchesAlbumSearch(listOf("sessions")))
    }

    @Test
    fun listeningTimeIsFlushedOnPauseAndTrackChangeWithoutCountingSeekOrPauseTime() {
        val song = PlaybackTrackSnapshot("song", "Test song", emptyList(), providerId = "local")
        val play = PlaybackSnapshot.EMPTY.copy(track = song, isPlaying = true, playbackId = 1L)
        val clock = DesktopListeningClock()
        assertNull(clock.update(play, 1_000L))
        assertNull(clock.update(play.copy(positionMs = 70_000L), 1_500L))
        assertEquals(DesktopPlayedTime(CatalogId("local", "song"), 1_200L), clock.update(play.copy(isPlaying = false), 2_200L))
        assertNull(clock.update(play, 60_000L))
        val repeat = play.copy(playbackId = 2L)
        assertEquals(DesktopPlayedTime(CatalogId("local", "song"), 800L), clock.update(repeat, 60_800L))
        assertEquals(DesktopPlayedTime(CatalogId("local", "song"), 2_000L), clock.update(PlaybackSnapshot.EMPTY, 120_000L))
    }
}
