package com.convx.music.catalog.presentation

import com.convx.music.catalog.CatalogEntry
import com.convx.music.catalog.CatalogError
import com.convx.music.catalog.CatalogId
import com.convx.music.catalog.CatalogLibraryCollection
import com.convx.music.catalog.CatalogResult
import com.convx.music.catalog.MusicCatalogRepository
import com.convx.music.catalog.YOUTUBE_MUSIC_PROVIDER
import com.convx.music.library.AddSongsToMusicPlaylist
import com.convx.music.library.CreateMusicPlaylist
import com.convx.music.library.MusicLibraryMutationError
import com.convx.music.library.MusicLibraryMutationResult
import com.convx.music.library.MusicPlaylistCreationResult
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

data class CatalogPlaylistSelection(val entry: CatalogEntry, val trackIds: List<String>)

data class CatalogPlaylistActionState(
    val selection: CatalogPlaylistSelection? = null,
    val playlists: List<CatalogEntry.Playlist> = emptyList(),
    val isLoadingPlaylists: Boolean = false,
    val isLoadingMorePlaylists: Boolean = false,
    val continuationToken: String? = null,
    val playlistError: String? = null,
    val pendingPlaylistIds: Set<CatalogId> = emptySet(),
    val isCreatingPlaylist: Boolean = false,
    val message: String? = null,
    val updatedPlaylistId: CatalogId? = null,
) {
    val isPickerVisible: Boolean get() = selection != null
    val isSaving: Boolean get() = pendingPlaylistIds.isNotEmpty() || isCreatingPlaylist
}

/** Coordinates the editable remote playlists and track or album additions for a single picker. */
class CatalogPlaylistActionStateHolder(
    private val catalog: MusicCatalogRepository,
    private val addTracksToPlaylist: AddSongsToMusicPlaylist,
    private val createPlaylist: CreateMusicPlaylist,
    mainDispatcher: CoroutineDispatcher = Dispatchers.Main,
    private val workDispatcher: CoroutineDispatcher = Dispatchers.Default,
) {
    private val scope = CoroutineScope(SupervisorJob() + mainDispatcher)
    private val mutableState = MutableStateFlow(CatalogPlaylistActionState())
    private var playlistRequest: Job? = null

    val state: StateFlow<CatalogPlaylistActionState> = mutableState.asStateFlow()

    fun openPicker(track: CatalogEntry.Track) = openPicker(track, listOf(track))

    fun openPicker(album: CatalogEntry.Album, tracks: List<CatalogEntry.Track>) =
        openPicker(entry = album, tracks = tracks)

    private fun openPicker(entry: CatalogEntry, tracks: List<CatalogEntry.Track>) {
        val current = mutableState.value
        if (current.isSaving) return
        if (tracks.isEmpty() || tracks.any { it.id.providerId != YOUTUBE_MUSIC_PROVIDER || it.id.value.isBlank() }) {
            mutableState.value = current.copy(message = "This ${entry.playlistItemName()} can't be added to a playlist.")
            return
        }

        playlistRequest?.cancel()
        mutableState.value = CatalogPlaylistActionState(
            selection = CatalogPlaylistSelection(entry, tracks.map { it.id.value }),
            isLoadingPlaylists = true,
        )
        playlistRequest = scope.launch { loadPlaylistPage() }
    }

    fun loadMorePlaylists() {
        val current = mutableState.value
        val token = current.continuationToken ?: return
        if (!current.isPickerVisible || current.isLoadingPlaylists || current.isLoadingMorePlaylists) return
        playlistRequest?.cancel()
        playlistRequest = scope.launch { loadPlaylistPage(token, append = true) }
    }

    fun retryPlaylists() {
        val current = mutableState.value
        if (!current.isPickerVisible || current.isLoadingPlaylists || current.isLoadingMorePlaylists) return
        playlistRequest?.cancel()
        playlistRequest = scope.launch {
            val append = current.playlists.isNotEmpty()
            loadPlaylistPage(current.continuationToken.takeIf { append }, append = append)
        }
    }

    fun addToPlaylist(playlist: CatalogEntry.Playlist) {
        val current = mutableState.value
        val selection = current.selection ?: return
        if (current.isSaving) return
        if (!playlist.isEditable || playlist.id.providerId != YOUTUBE_MUSIC_PROVIDER || playlist.id.value.isBlank()) {
            mutableState.value = current.copy(message = "This playlist can't be changed.")
            return
        }

        mutableState.value = current.copy(
            pendingPlaylistIds = setOf(playlist.id),
            message = null,
        )
        scope.launch {
            val result = addSelection(playlist.id, selection)
            val latest = mutableState.value
            mutableState.value = when (result) {
                MusicLibraryMutationResult.Success -> latest.copy(
                    selection = null,
                    pendingPlaylistIds = emptySet(),
                    message = "Added to ${playlist.title}.",
                    updatedPlaylistId = playlist.id,
                )
                is MusicLibraryMutationResult.Failure -> latest.copy(
                    pendingPlaylistIds = emptySet(),
                    message = result.error.toMessage(),
                )
            }
        }
    }

    fun createPlaylistAndAdd(title: String) {
        val current = mutableState.value
        val selection = current.selection ?: return
        if (current.isSaving) return
        val normalizedTitle = title.trim()
        if (normalizedTitle.isBlank()) {
            mutableState.value = current.copy(message = "Enter a playlist name first.")
            return
        }
        mutableState.value = current.copy(isCreatingPlaylist = true, message = null)
        scope.launch {
            val created = try {
                withContext(workDispatcher) { createPlaylist(normalizedTitle) }
            } catch (cancellation: CancellationException) {
                throw cancellation
            } catch (_: Exception) {
                MusicPlaylistCreationResult.Failure(MusicLibraryMutationError.UNAVAILABLE)
            }

            when (created) {
                is MusicPlaylistCreationResult.Failure -> {
                    mutableState.value = mutableState.value.copy(
                        isCreatingPlaylist = false,
                        message = created.error.toMessage(),
                    )
                }
                is MusicPlaylistCreationResult.Success -> {
                    val playlist = CatalogEntry.Playlist(
                        id = CatalogId(YOUTUBE_MUSIC_PROVIDER, created.playlistId),
                        title = normalizedTitle,
                        artworkUrls = emptyList(),
                        description = null,
                        trackCount = 0,
                        isEditable = true,
                    )
                    val added = addSelection(playlist.id, selection)
                    val latest = mutableState.value
                    val updatedPlaylists = (latest.playlists + playlist).distinctBy(CatalogEntry.Playlist::id)
                    mutableState.value = when (added) {
                        MusicLibraryMutationResult.Success -> latest.copy(
                            selection = null,
                            playlists = updatedPlaylists,
                            isCreatingPlaylist = false,
                            message = "Created and added to $normalizedTitle.",
                        )
                        is MusicLibraryMutationResult.Failure -> latest.copy(
                            playlists = updatedPlaylists,
                            isCreatingPlaylist = false,
                            message = "Playlist created, but couldn't add the ${selection.entry.playlistItemName()}. ${added.error.toMessage()}",
                        )
                    }
                }
            }
        }
    }

    fun dismissPicker() {
        playlistRequest?.cancel()
        playlistRequest = null
        mutableState.value = mutableState.value.copy(
            selection = null,
            playlists = emptyList(),
            isLoadingPlaylists = false,
            isLoadingMorePlaylists = false,
            continuationToken = null,
            playlistError = null,
        )
    }

    fun clearMessage() {
        mutableState.value = mutableState.value.copy(message = null)
    }

    fun close() {
        playlistRequest?.cancel()
        scope.cancel()
    }

    private suspend fun addSelection(playlistId: CatalogId, selection: CatalogPlaylistSelection): MusicLibraryMutationResult =
        try {
            withContext(workDispatcher) { addTracksToPlaylist(playlistId.value, selection.trackIds) }
        } catch (cancellation: CancellationException) {
            throw cancellation
        } catch (_: Exception) {
            MusicLibraryMutationResult.Failure(MusicLibraryMutationError.UNAVAILABLE)
        }

    private suspend fun loadPlaylistPage(token: String? = null, append: Boolean = false) {
        val selection = mutableState.value.selection ?: return
        mutableState.value = mutableState.value.copy(
            isLoadingPlaylists = !append,
            isLoadingMorePlaylists = append,
            playlistError = null,
        )

        val result = try {
            withContext(workDispatcher) {
                catalog.library(CatalogLibraryCollection.PLAYLISTS, token)
            }
        } catch (cancellation: CancellationException) {
            throw cancellation
        } catch (_: Exception) {
            CatalogResult.Failure(CatalogError.Unknown)
        }

        val latest = mutableState.value
        if (latest.selection !== selection) return
        mutableState.value = when (result) {
            is CatalogResult.Success -> {
                val pagePlaylists = result.value.entries
                    .filterIsInstance<CatalogEntry.Playlist>()
                    .filter { it.isEditable && it.id.providerId == YOUTUBE_MUSIC_PROVIDER }
                val nextToken = result.value.continuationToken
                if (append && nextToken != null && nextToken == token) {
                    latest.copy(
                        isLoadingPlaylists = false,
                        isLoadingMorePlaylists = false,
                        playlistError = "Couldn't load more playlists. Try again.",
                    )
                } else {
                    val combinedPlaylists = if (append) {
                        (latest.playlists + pagePlaylists).distinctBy(CatalogEntry.Playlist::id)
                    } else {
                        pagePlaylists
                    }
                    latest.copy(
                        playlists = combinedPlaylists,
                        isLoadingPlaylists = false,
                        isLoadingMorePlaylists = false,
                        continuationToken = nextToken,
                        playlistError = if (combinedPlaylists.isEmpty() && nextToken == null) {
                            "No editable playlists found."
                        } else {
                            null
                        },
                    )
                }
            }
            is CatalogResult.Failure -> latest.copy(
                isLoadingPlaylists = false,
                isLoadingMorePlaylists = false,
                playlistError = result.error.toMessage(),
            )
        }
    }
}

private fun CatalogEntry.playlistItemName(): String = if (this is CatalogEntry.Album) "album" else "track"

private fun MusicLibraryMutationError.toMessage(): String = when (this) {
    MusicLibraryMutationError.UNAUTHORIZED -> "Sign in again to update your music library."
    MusicLibraryMutationError.OFFLINE -> "You're offline. Playlist changes need a connection."
    MusicLibraryMutationError.REJECTED -> "The music service couldn't update this playlist."
    MusicLibraryMutationError.UNAVAILABLE -> "Couldn't update your music library. Try again."
}
