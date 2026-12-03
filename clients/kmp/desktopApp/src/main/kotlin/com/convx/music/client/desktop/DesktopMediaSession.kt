package com.convx.music.client.desktop

import com.convx.music.playback.PlaybackPhase
import com.convx.music.playback.PlaybackSnapshot
import dev.nucleusframework.media.control.MediaControlEvent
import dev.nucleusframework.media.control.MediaControlService
import dev.nucleusframework.media.control.MediaMetadata
import dev.nucleusframework.media.control.MediaPlaybackState
import dev.nucleusframework.media.control.MediaPlaybackStatus
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.isActive
import kotlinx.coroutines.withContext

internal data class DesktopMediaSessionUpdate(
    val playbackId: Long?,
    val metadata: MediaMetadata,
    val state: MediaPlaybackState,
)

internal fun PlaybackSnapshot.toMediaSessionUpdate(previousPlaybackId: Long?): DesktopMediaSessionUpdate {
    val song = track
    val artist = song?.artists?.firstOrNull { it.isNotBlank() }?.trim()
    val ready = phase == PlaybackPhase.READY
    val stalled = phase == PlaybackPhase.BUFFERING && playbackId == previousPlaybackId
    if ((!ready && !stalled) || song == null || song.title.isBlank() || artist == null) {
        return DesktopMediaSessionUpdate(null, MediaMetadata(), MediaPlaybackState(MediaPlaybackStatus.STOPPED, 0))
    }
    return DesktopMediaSessionUpdate(
        playbackId,
        MediaMetadata(title = song.title.trim(), artist = artist, duration = durationMs?.takeIf { it > 0 }),
        MediaPlaybackState(
            status = if (ready && isPlaying) MediaPlaybackStatus.PLAYING else MediaPlaybackStatus.PAUSED,
            positionMs = positionMs.coerceAtLeast(0),
        ),
    )
}

internal suspend fun publishDesktopMediaSession(playback: DesktopMusicController): Unit = withContext(Dispatchers.IO) {
    if (!MediaControlService.isAvailable()) return@withContext
    val lifetime = currentCoroutineContext()
    MediaControlService.configure(dbusName = "org.mpris.MediaPlayer2.convx", displayName = DESKTOP_APP_NAME)
    try {
        MediaControlService.attach { event ->
            if (!lifetime.isActive) return@attach
            when (event) {
                MediaControlEvent.Play -> playback.play()
                MediaControlEvent.Pause, MediaControlEvent.Stop -> playback.pause()
                MediaControlEvent.Toggle -> playback.togglePlayPause()
                MediaControlEvent.Next -> playback.requestSkip(forward = true)
                MediaControlEvent.Previous -> playback.requestSkip(forward = false)
                is MediaControlEvent.SeekBy -> playback.seekTo(playback.playbackSnapshot.value.positionMs + event.offsetMs)
                is MediaControlEvent.SetPosition -> playback.seekTo(event.positionMs)
                else -> Unit
            }
        }
        var previous: DesktopMediaSessionUpdate? = null
        playback.playbackSnapshot.collect { snapshot ->
            val update = snapshot.toMediaSessionUpdate(previous?.playbackId)
            if (update.metadata != previous?.metadata || update.playbackId != previous?.playbackId) {
                MediaControlService.setMetadata(update.metadata)
            }
            if (update.state != previous?.state) MediaControlService.setPlaybackState(update.state)
            previous = update
        }
    } finally {
        MediaControlService.detach()
    }
}
