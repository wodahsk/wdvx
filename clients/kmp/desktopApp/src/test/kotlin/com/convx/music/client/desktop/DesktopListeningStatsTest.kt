package com.convx.music.client.desktop

import com.convx.music.catalog.CatalogId
import com.convx.music.playback.PlaybackAlbum
import com.convx.music.playback.PlaybackRequestTrack
import com.convx.music.playback.PlaybackSnapshot
import com.convx.music.playback.PlaybackTrackSnapshot
import org.junit.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

class DesktopListeningStatsTest {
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
