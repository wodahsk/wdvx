package com.convx.music.client.desktop

import com.convx.music.playback.PlaybackPhase
import com.convx.music.playback.PlaybackSnapshot
import com.convx.music.playback.PlaybackTrackSnapshot
import dev.nucleusframework.media.control.MediaPlaybackStatus
import org.junit.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class DesktopMediaSessionTest {
    private val playing = PlaybackSnapshot.EMPTY.copy(
        track = PlaybackTrackSnapshot("track", "Song", listOf(" ", "Artist"), artworkUrl = "file:///private/cover.png"),
        phase = PlaybackPhase.READY,
        isPlaying = true,
        positionMs = 5_000,
        durationMs = 180_000,
        playbackId = 4,
    )

    @Test
    fun publishesTheTrackAndTimelineWithoutItsFileOrArtworkPath() {
        val update = playing.toMediaSessionUpdate(null)
        assertEquals("Song", update.metadata.title)
        assertEquals("Artist", update.metadata.artist)
        assertEquals(180_000L, update.metadata.duration)
        assertNull(update.metadata.coverUrl)
        assertEquals(MediaPlaybackStatus.PLAYING, update.state.status)
        assertEquals(5_000L, update.state.positionMs)
        assertEquals(MediaPlaybackStatus.PAUSED, playing.copy(isPlaying = false).toMediaSessionUpdate(4).state.status)
    }

    @Test
    fun doesNotAnnounceUnplayedOrUntaggedTracksAndClearsEndedPlayback() {
        val stalled = playing.copy(phase = PlaybackPhase.BUFFERING, isPlaying = false)
        assertEquals(MediaPlaybackStatus.PAUSED, stalled.toMediaSessionUpdate(4).state.status)
        val stopped = listOf(
            stalled.copy(playbackId = 5),
            playing.copy(phase = PlaybackPhase.ENDED),
            playing.copy(track = playing.track?.copy(artists = emptyList())),
        )
        for (snapshot in stopped) {
            val update = snapshot.toMediaSessionUpdate(4)
            assertEquals(MediaPlaybackStatus.STOPPED, update.state.status)
            assertNull(update.metadata.title)
        }
    }
}
