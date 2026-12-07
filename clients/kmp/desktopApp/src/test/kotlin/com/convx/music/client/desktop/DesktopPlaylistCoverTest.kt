package com.convx.music.client.desktop

import androidx.room.Room
import com.convx.music.library.PlaylistSyncTrack
import com.convx.music.library.data.MusicLibraryDatabase
import com.convx.music.library.data.RoomPlaylistRepository
import com.convx.music.library.data.buildMusicLibraryDatabase
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.runBlocking
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.awt.image.BufferedImage
import javax.imageio.ImageIO
import kotlin.test.*

class DesktopPlaylistCoverTest {
    @get:Rule val temporary = TemporaryFolder()

    @Test
    fun automaticArtUsesFourTracksInOrderAndCustomArtCanBeReset() = runBlocking {
        val root = temporary.root
        val database = buildMusicLibraryDatabase(Room.databaseBuilder<MusicLibraryDatabase>(root.resolve("library.db").path))
        val repository = RoomPlaylistRepository(database)
        val library = DesktopMediaLibrary(root.resolve("index.json"), root.resolve("art"), repository)
        try {
            val id = assertNotNull(repository.createLocalPlaylist("Test playlist"))
            val songs = (1..5).map { number ->
                PlaylistSyncTrack("song-$number", "Song $number", emptyList(), 30, "https://example.org/$number.png",
                    null, null, null, false, null, null, false)
            }
            repository.saveTracks(songs)
            assertTrue(repository.addSongs(id, songs.map { it.id }))
            suspend fun tiles() = repository.observePlaylistCoverArt(id).first().asSequence().playlistCoverTiles()
            assertEquals(songs.take(4).map { it.thumbnailUrl }, tiles())
            repository.movePlaylistSong(id, 4, 0)
            val expected = listOf(songs.last().thumbnailUrl) + songs.take(3).map { it.thumbnailUrl }
            assertEquals(expected, tiles())

            val image = temporary.newFile("cover.png")
            ImageIO.write(BufferedImage(24, 24, BufferedImage.TYPE_INT_RGB), "png", image)
            val key = localPlaylistCoverId(id)
            library.setPlaylistCover(key, image).join()
            val selected = assertNotNull(library.playlistCoverFile(library.state.value.index.playlistCovers[key.playlistCoverKey()]))
            assertContentEquals(image.readBytes(), selected.readBytes())
            library.setPlaylistCover(key, null).join()
            assertNull(library.state.value.index.playlistCovers[key.playlistCoverKey()])
            assertFalse(selected.exists())
            assertEquals(expected, tiles())
            assertTrue(image.exists())
        } finally {
            library.close()
            database.close()
        }
    }

    @Test
    fun skipsStreamArtworkAndIdenticalLocalImagesBeforeTakingFourCovers() {
        val first = temporary.newFile("embedded-1.png").apply { writeBytes(byteArrayOf(1, 2, 3)) }
        val duplicate = temporary.newFile("embedded-2.png").apply { writeBytes(first.readBytes()) }
        val other = (4..7).map { value ->
            temporary.newFile("art-$value.png").apply { writeBytes(byteArrayOf(value.toByte())) }.toURI().toString()
        }
        val covers = sequenceOf(first.toURI().toString(), duplicate.toURI().toString(), "https://example.org/old.png") + other.asSequence()
        assertEquals(listOf(first.toURI().toString()) + other.take(3), covers.mapNotNull(::desktopLocalArtworkUri).playlistCoverTiles())
    }
}
