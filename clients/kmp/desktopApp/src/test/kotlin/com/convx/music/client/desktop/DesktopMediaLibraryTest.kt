package com.convx.music.client.desktop

import com.convx.music.library.*
import com.convx.music.playback.*
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.*
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.ByteArrayInputStream
import java.io.File
import java.net.URI
import javax.sound.sampled.*
import kotlin.test.*

class DesktopMediaLibraryTest {
    @get:Rule val temporary = TemporaryFolder()

    @Test
    fun customAlbumsUseRegisteredFoldersAndKeepExistingDownloadAlbums() = runBlocking {
        val indexFile = File(temporary.root, "index.json")
        val music = temporary.newFolder("Music")
        val audio = File(music.resolve("disc").apply { mkdir() }, "song.wav").apply { createNewFile() }
        val outside = File(temporary.newFolder("Music backup"), "song.wav").apply { createNewFile() }
        val download = temporary.newFile("download.m4a")
        val track = PlaybackRequestTrack("youtube_music", "old-track", "Downloaded", emptyList())
        val downloadedTrack = DesktopLibraryTrack(download.toURI().toString(), download.path, track.title, downloadedFrom = track)
        val localTrack = DesktopLibraryTrack(audio.toURI().toString(), audio.path, "Song")
        val outsideTrack = DesktopLibraryTrack(outside.toURI().toString(), outside.path, "Outside")
        val legacy = DesktopCustomAlbum("old-album", "Old download album", listOf(track.catalogId()))
        indexFile.writeText(Json.encodeToString(DesktopMediaIndex(
            folders = listOf(music.path),
            tracks = listOf(localTrack, outsideTrack, downloadedTrack),
            downloads = listOf(DesktopDownload(track, download.name, DesktopDownloadStatus.COMPLETE)),
            customAlbums = listOf(legacy),
        )))
        assertContains(indexFile.readText(), "\"downloadAlbums\"")
        val artwork = File(temporary.root, "art")
        val writer = RecordingLibraryWriter()
        val library = DesktopMediaLibrary(indexFile, artwork, writer)
        val song = localTrack.request().catalogId()
        val id = try {
            assertNull(library.saveCustomAlbum(null, "Album", listOf(outsideTrack.request().catalogId())))
            assertNull(library.saveCustomAlbum(null, "Album", listOf(track.catalogId())))
            assertNull(library.saveCustomAlbum(null, "  ", listOf(song)))
            assertNotNull(library.saveCustomAlbum(null, " Offline ", listOf(song, song)))
        } finally { library.close() }

        val reopened = DesktopMediaLibrary(indexFile, artwork, writer)
        try {
            reopened.awaitReady()
            assertEquals(listOf(legacy, DesktopCustomAlbum(id, "Offline", listOf(song))), reopened.state.value.index.customAlbums)
            assertEquals(download.path, reopened.state.value.index.customAlbumTracks()[track.catalogId()]?.filePath)
            assertEquals(id, reopened.saveCustomAlbum(id, "Renamed", listOf(song)))
            assertEquals("Renamed", reopened.state.value.index.customAlbums.last().title)
            reopened.deleteCustomAlbum(id)
            assertEquals(listOf(legacy), reopened.state.value.index.customAlbums)
            assertTrue(audio.isFile)
            assertTrue(download.isFile)
        } finally { reopened.close() }
    }

    @Test
    fun scansPersistsAndRemovesFolderWithoutDeletingMusic() = runBlocking {
        val music = temporary.newFolder("Music")
        val audio = File(music, "fixture.wav")
        val format = AudioFormat(44_100f, 16, 1, true, false)
        AudioInputStream(ByteArrayInputStream(ByteArray(88_200)), format, 44_100).use { AudioSystem.write(it, AudioFileFormat.Type.WAVE, audio) }
        val index = File(temporary.root, "index.json")
        val writer = RecordingLibraryWriter()
        val library = DesktopMediaLibrary(index, File(temporary.root, "art"), writer)
        library.addFolder(music).join()
        val loaded = withTimeout(20_000) { library.state.first { !it.scanning && it.index.tracks.size == 1 } }
        val track = loaded.index.tracks.single()
        assertEquals("fixture", track.title)
        assertTrue(requireNotNull(track.durationMs) in 990L..1010L)
        assertEquals(audio.toURI().toString(), track.id)
        assertEquals(1, writer.tracks.size)
        library.setFavorite(track.id, true).join()
        library.close()

        val reopened = DesktopMediaLibrary(index, File(temporary.root, "art"), writer)
        reopened.awaitReady()
        assertTrue(reopened.state.value.index.tracks.single().favorite)
        val offline = FixedPlaybackSettings(PlaybackSettings(localMode = true))
        var onlineCalls = 0
        val resolver = DesktopLocalAudioStreamResolver(object : AudioStreamResolver {
            override suspend fun resolve(track: PlaybackRequestTrack): Result<PlaybackAudioStream> { onlineCalls++; return Result.failure(Exception("Network must not be used")) }
        }, reopened, offline)
        val stream = resolver.resolve(track.request()).getOrThrow()
        assertEquals(audio.canonicalFile, File(URI(stream.url)).canonicalFile)
        assertEquals(0, onlineCalls)
        assertTrue(resolver.resolve(PlaybackRequestTrack("youtube_music", "not-downloaded", "Online", emptyList())).isFailure)
        assertEquals(0, onlineCalls)

        val decoder = DesktopAudioTranscoder()
        val decoded = decoder.transcode(audio.path, track.durationMs)
        assertTrue(decoded.toFile().length() > 44)
        decoder.delete(decoded)
        decoder.close()
        assertTrue(audio.isFile, "Decoded temporary audio must never take ownership of the source file")
        reopened.removeFolder(music.canonicalPath).join()
        withTimeout(10_000) { reopened.state.first { !it.scanning && it.index.tracks.isEmpty() } }
        assertTrue(audio.isFile, "Removing a folder only removes library entries")
        reopened.close()
    }
}

internal class RecordingLibraryWriter : MusicLibraryWriter {
    val tracks = mutableListOf<PlaylistSyncTrack>()
    override suspend fun savePlaylist(playlist: PlaylistDetail) = Unit
    override suspend fun createLocalPlaylist(name: String, description: String?) = "playlist"
    override suspend fun saveTracks(tracks: List<PlaylistSyncTrack>) { this.tracks.addAll(tracks) }
}

internal class FixedPlaybackSettings(private var value: PlaybackSettings) : PlaybackSettingsRepository {
    override fun observeSettings() = flowOf(value)
    override suspend fun getSettings() = value
    override suspend fun updateSettings(transform: (PlaybackSettings) -> PlaybackSettings): PlaybackSettings { value = transform(value); return value }
}
