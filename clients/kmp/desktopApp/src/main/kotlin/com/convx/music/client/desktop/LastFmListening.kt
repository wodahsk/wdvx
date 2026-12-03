package com.convx.music.client.desktop

import com.convx.music.playback.PlaybackSnapshot
import com.convx.music.playback.PlaybackTrackSnapshot

internal data class LastFmPlaybackUpdate(
    val title: String,
    val artist: String,
    val durationSeconds: Long?,
    val startedAtSeconds: Long,
    val scrobble: Boolean,
)

/** Counts time spent playing, independently of seeks and restored playhead positions. */
internal class LastFmListening {
    private var current: Listen? = null

    fun update(snapshot: PlaybackSnapshot, elapsedMs: Long, unixSeconds: Long): List<LastFmPlaybackUpdate> =
        buildList {
            val previous = current
            val track = snapshot.track
            if (previous != null) {
                val samePlay = previous.playbackId == snapshot.playbackId && previous.track == track
                if (previous.isPlaying) previous.listenedMs += (elapsedMs - previous.lastUpdateMs).coerceAtLeast(0)
                previous.lastUpdateMs = elapsedMs
                if (samePlay) previous.durationMs = snapshot.durationMs ?: previous.durationMs
                val duration = previous.durationMs
                if (!previous.submitted && duration != null && duration > 30_000L &&
                    previous.listenedMs >= minOf(duration / 2, 240_000L)
                ) {
                    previous.submitted = true
                    add(previous.event(scrobble = true))
                }
                if (samePlay) {
                    previous.isPlaying = snapshot.isPlaying
                    return@buildList
                }
            }

            current = null
            if (!snapshot.isPlaying || track == null || track.title.isBlank()) return@buildList
            val artist = track.artists.firstOrNull(String::isNotBlank)?.trim() ?: return@buildList
            val next = Listen(snapshot.playbackId, track, artist, elapsedMs, unixSeconds, snapshot.durationMs)
            current = next
            add(next.event(scrobble = false))
        }

    private class Listen(
        val playbackId: Long,
        val track: PlaybackTrackSnapshot,
        val artist: String,
        var lastUpdateMs: Long,
        val startedAtSeconds: Long,
        var durationMs: Long?,
    ) {
        var isPlaying = true
        var listenedMs = 0L
        var submitted = false

        fun event(scrobble: Boolean) = LastFmPlaybackUpdate(
            title = track.title.trim(),
            artist = artist,
            durationSeconds = durationMs?.takeIf { it >= 1_000L }?.div(1_000L),
            startedAtSeconds = startedAtSeconds,
            scrobble = scrobble,
        )
    }
}
