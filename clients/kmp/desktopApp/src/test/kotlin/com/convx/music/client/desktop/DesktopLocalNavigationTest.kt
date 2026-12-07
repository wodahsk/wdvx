package com.convx.music.client.desktop

import com.convx.music.library.*
import com.convx.music.playback.PlaybackRequestTrack
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.*
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File
import java.lang.reflect.Proxy
import kotlin.test.*

class DesktopLocalNavigationTest {
    @get:Rule val temporary = TemporaryFolder()

    private val playlists = Proxy.newProxyInstance(PlaylistRepository::class.java.classLoader, arrayOf(PlaylistRepository::class.java)) { _, method, _ ->
        when (method.name) {
            "observePlaylists" -> flowOf(emptyList<PlaylistSummary>())
            "observePlaylistTracks" -> flowOf(emptyList<PlaylistTrack>())
            else -> error("Unexpected playlist operation: ${method.name}")
        }
    } as PlaylistRepository

    @Test fun previousOnlineSearchCannotHideSongsWhenOpeningLocalMusic() = runBlocking {
        val writer = RecordingLibraryWriter()
        val media = DesktopMediaLibrary(File(temporary.root, "index.json"), File(temporary.root, "art"), writer)
        media.awaitReady()
        media.updateIndex { it.copy(tracks = listOf(DesktopLibraryTrack("local:first", "first.wav", "My local song"),
            DesktopLibraryTrack("local:second", "second.wav", "Another song"))) }
        val holder = DesktopLocalLibraryStateHolder(media, playlists, writer, Dispatchers.Default)
        try {
            holder.show(DesktopDestination.LOCAL_MUSIC, "an unrelated online artist")
            val library = withTimeout(5_000) { holder.state.first { it.songs.size == 2 } }
            assertEquals("", library.query)
            holder.show(DesktopDestination.SEARCH, "Another")
            val search = withTimeout(5_000) { holder.state.first { it.query == "Another" } }
            assertEquals(listOf("Another song"), search.songs.map { it.track.title })
            holder.show(DesktopDestination.ALBUMS, "Another")
            withTimeout(5_000) { holder.state.first { it.title == "Albums" && it.query.isEmpty() } }
            Unit
        } finally { holder.close(); media.close() }
    }

    @Test fun artistsUpdateWhileTheLibraryIsOpen() = runBlocking {
        val writer = RecordingLibraryWriter()
        val media = DesktopMediaLibrary(File(temporary.root, "index.json"), File(temporary.root, "art"), writer)
        val holder = DesktopLocalLibraryStateHolder(media, playlists, writer, Dispatchers.Default)
        try {
            val local = DesktopLibraryTrack("first", "first.wav", "Local song", listOf("Local artist"))
            media.updateIndex { it.copy(tracks = listOf(local)) }
            holder.show(DesktopDestination.ARTISTS)
            withTimeout(5_000) { holder.state.first { it.groups.map { group -> group.title } == listOf("Local artist") } }

            val download = PlaybackRequestTrack("youtube_music", "second", "Downloaded song", listOf("New artist"))
            media.updateIndex { index -> index.copy(tracks = index.tracks + DesktopLibraryTrack(
                "second", "second.m4a", download.title, download.artists, downloadedFrom = download,
            )) }
            val updated = withTimeout(5_000) { holder.state.first { it.groups.size == 2 } }
            assertEquals(listOf("Local artist", "New artist"), updated.groups.map { it.title })
            holder.openGroup(DesktopLocalRoute.Artist("New artist"))
            assertEquals(download, withTimeout(5_000) { holder.state.first { it.title == "New artist" } }.songs.single().track)
        } finally { holder.close(); media.close() }
    }

    @Test fun historyKeepsOldRecordsButHidesStreamsFromRemovedSources() = runBlocking {
        val writer = RecordingLibraryWriter()
        val indexFile = File(temporary.root, "index.json")
        val artwork = File(temporary.root, "art")
        val legacy = DesktopLibraryTrack("first", "first.wav", "Previously played", lastPlayedAt = 1L)
        val song = PlaybackRequestTrack("youtube_music", "shared-id", "Streamed song", listOf("Artist"))
        val anotherProvider = song.copy(providerId = "spine:fixture", title = "Another stream")
        val library = DesktopMediaLibrary(indexFile, artwork, writer)
        try {
            library.updateIndex { it.copy(tracks = listOf(legacy)) }
            library.recordPlayed(song).join()
            library.recordPlayed(anotherProvider).join()
            library.recordPlayed(song).join()
        } finally { library.close() }

        val reopened = DesktopMediaLibrary(indexFile, artwork, writer)
        val holder = DesktopLocalLibraryStateHolder(reopened, playlists, writer, Dispatchers.Default)
        try {
            holder.show(DesktopDestination.HISTORY)
            val history = withTimeout(5_000) { holder.state.first { it.title == "History" && it.songs.size == 2 } }
            assertEquals(listOf(anotherProvider, legacy.request()), history.songs.map { it.track })
            assertTrue(history.media.index.recentPlays.any { it.track == song })
            assertEquals(1L, history.songs.last().playedAt)
            assertEquals(listOf(legacy), history.media.index.tracks)
        } finally { holder.close(); reopened.close() }
    }
}
