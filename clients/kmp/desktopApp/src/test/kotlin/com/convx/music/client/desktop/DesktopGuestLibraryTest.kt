package com.convx.music.client.desktop

import androidx.room.Room
import com.convx.music.catalog.CatalogAlbumReference
import com.convx.music.catalog.CatalogArtist
import com.convx.music.catalog.CatalogEntry
import com.convx.music.catalog.CatalogId
import com.convx.music.catalog.YOUTUBE_MUSIC_PROVIDER
import com.convx.music.library.PlaylistOrder
import com.convx.music.library.data.MusicLibraryDatabase
import com.convx.music.library.data.RoomPlaylistRepository
import com.convx.music.library.data.buildMusicLibraryDatabase
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class DesktopGuestLibraryTest {
    @get:Rule val temporary = TemporaryFolder()

    @Test
    fun savesFavouriteSongsAlbumsAndPlaylistEntriesAcrossRestartsWithoutAnAccount() = runBlocking {
        val index = temporary.newFile("media-index.json").apply { writeText("""{"folders":["previous-folder"]}""") }
        val artwork = temporary.root.resolve("artwork")
        val databasePath = temporary.root.resolve("library.db").path
        val album = CatalogEntry.Album(
            CatalogId(YOUTUBE_MUSIC_PROVIDER, "album-1"), "Test album", emptyList(),
            listOf(CatalogArtist(null, "Test artist")), "2026", 1,
        )
        val song = CatalogEntry.Track(
            CatalogId(YOUTUBE_MUSIC_PROVIDER, "shared:id"), "Test song", listOf("https://example.com/cover.png"),
            album.artists, CatalogAlbumReference(album.id, album.title), 150_000, false, false, true,
        )
        val fromAnotherProvider = song.copy(id = CatalogId("module:example", song.id.value), title = "Other song")

        val first = buildMusicLibraryDatabase(Room.databaseBuilder<MusicLibraryDatabase>(databasePath))
        val writer = RoomPlaylistRepository(first)
        val media = DesktopMediaLibrary(index, artwork, writer)
        val local = DesktopLocalLibraryStateHolder(media, writer, writer, Dispatchers.Default)
        val playlistId = try {
            val download = DesktopLibraryTrack(
                "file:///offline-song.webm", "offline-song.webm", song.title, song.artists.map { it.name },
                downloadedFrom = song.playbackRequest(),
            )
            media.updateIndex { it.copy(tracks = listOf(download),
                customAlbums = listOf(DesktopCustomAlbum("custom", "Saved mix", listOf(song.id)))) }
            media.setFavoriteTrack(song, true).join()
            media.setFavoriteAlbum(album, true).join()
            media.setFavoriteLocalAlbum("test artist\u0000local album", true).join()
            media.setFavoriteLocalAlbum(customAlbumKey("custom"), true).join()
            media.setFavoriteArtist("Test artist", true).join()
            assertTrue(local.createPlaylistAndAdd("Minha playlist", song.toLocalSong()))
            val playlist = writer.observePlaylists(PlaylistOrder.NAME, false).first().single()
            assertTrue(playlist.isLocal)
            assertTrue(local.addToPlaylist(playlist.id, fromAnotherProvider.toLocalSong()))
            playlist.id
        } finally {
            local.close()
            media.close()
            first.close()
        }

        val reopened = buildMusicLibraryDatabase(Room.databaseBuilder<MusicLibraryDatabase>(databasePath))
        val repo = RoomPlaylistRepository(reopened)
        val savedMedia = DesktopMediaLibrary(index, artwork, repo)
        val library = DesktopLocalLibraryStateHolder(savedMedia, repo, repo, Dispatchers.Default)
        try {
            savedMedia.awaitReady()
            assertEquals(listOf("previous-folder"), savedMedia.state.value.index.folders)
            assertEquals(listOf(album), savedMedia.state.value.index.favoriteAlbums)
            assertEquals(setOf("test artist\u0000local album", customAlbumKey("custom")), savedMedia.state.value.index.favoriteLocalAlbumKeys)
            assertEquals("Saved mix", savedMedia.state.value.index.albumGroups().single { it.favorite }.title)
            assertEquals("Test artist", savedMedia.state.value.index.artistGroups().single { it.favorite }.title)
            library.show(DesktopDestination.LIKED)
            val favourites = withTimeout(5_000) { library.state.first { it.songs.size == 1 } }
            assertEquals(song.id, favourites.songs.single().track.catalogId())
            library.openPlaylist(playlistId)
            val playlist = withTimeout(5_000) { library.state.first { it.songs.size == 2 } }
            assertEquals(listOf(song.id, fromAnotherProvider.id), playlist.songs.map { it.track.catalogId() })
            assertEquals(song.artworkUrls.single(), playlist.songs.first().track.artworkUrl)
            assertTrue(playlist.songs.first().favorite)
            savedMedia.setFavoriteTrack(song, false).join()
            val cleared = withTimeout(5_000) { library.state.first { it.songs.size == 2 && !it.songs.first().favorite } }
            assertFalse(cleared.songs.first().favorite)
            assertFalse(savedMedia.state.value.index.tracks.single().favorite)
        } finally {
            library.close()
            savedMedia.close()
            reopened.close()
        }
    }
}
