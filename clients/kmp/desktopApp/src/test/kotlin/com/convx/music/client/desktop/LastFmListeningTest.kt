package com.convx.music.client.desktop

import com.convx.music.playback.PlaybackPhase
import com.convx.music.playback.PlaybackSnapshot
import com.convx.music.playback.PlaybackTrackSnapshot
import org.junit.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class LastFmListeningTest {
    private val track = PlaybackTrackSnapshot("track", "Song", listOf("Artist", "Guest"))
    private val playing = PlaybackSnapshot.EMPTY.copy(
        track = track,
        phase = PlaybackPhase.READY,
        isPlaying = true,
        playWhenReady = true,
        durationMs = 60_000L,
        playbackId = 1L,
    )

    @Test
    fun sendsNowPlayingThenScrobblesOnceWithoutCountingSeeksOrPauses() {
        val listening = LastFmListening()
        val start = listening.update(playing, 0, 100).single()
        assertFalse(start.scrobble)
        assertEquals("Artist", start.artist)
        assertTrue(listening.update(playing.copy(positionMs = 58_000), 1_000, 101).isEmpty())
        val paused = playing.copy(isPlaying = false, playWhenReady = false)
        assertTrue(listening.update(paused, 5_000, 105).isEmpty())
        assertTrue(listening.update(playing, 60_000, 160).isEmpty())
        val scrobble = listening.update(playing, 85_000, 185).single()
        assertTrue(scrobble.scrobble)
        assertEquals(100L, scrobble.startedAtSeconds)
        assertTrue(listening.update(playing, 90_000, 190).isEmpty())
        assertFalse(listening.update(playing.copy(playbackId = 2L), 90_001, 190).single().scrobble)
    }

    @Test
    fun usesFourMinuteCapAndSkipsScrobblingShortTracks() {
        val longTrack = playing.copy(durationMs = 600_000L)
        val listening = LastFmListening()
        listening.update(longTrack, 0, 100)
        assertTrue(listening.update(longTrack, 239_999, 339).isEmpty())
        assertTrue(listening.update(longTrack, 240_000, 340).single().scrobble)

        val shortTrack = playing.copy(durationMs = 30_000L, playbackId = 2L)
        assertFalse(listening.update(shortTrack, 240_001, 340).single().scrobble)
        assertTrue(listening.update(shortTrack, 270_001, 370).isEmpty())
        val untagged = playing.copy(track = track.copy(artists = emptyList()), playbackId = 3L)
        assertTrue(listening.update(untagged, 270_002, 370).isEmpty())
    }
}
