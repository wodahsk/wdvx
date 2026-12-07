package com.convx.music.client.desktop

import com.convx.music.catalog.CatalogId
import com.convx.music.library.*
import com.convx.music.playback.PlaybackRequestTrack
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.*

internal sealed interface DesktopLocalRoute {
    data class Collection(val destination: DesktopDestination) : DesktopLocalRoute
    data class Album(val key: String) : DesktopLocalRoute
    data class CustomAlbum(val id: String) : DesktopLocalRoute
    data class Artist(val name: String) : DesktopLocalRoute
    data class Playlist(val id: String) : DesktopLocalRoute
    data class Folder(val path: String) : DesktopLocalRoute
}

private data class LocalNavigation(
    val route: DesktopLocalRoute,
    val history: List<DesktopLocalRoute> = emptyList(),
    val forward: List<DesktopLocalRoute> = emptyList(),
    val query: String = "",
)
internal data class DesktopLocalSong(
    val libraryId: String,
    val track: PlaybackRequestTrack,
    val album: String? = null,
    val favorite: Boolean = false,
    val playlistEntry: PlaylistEntryReference? = null,
    val position: Int = 0,
    val playedAt: Long? = null,
)

internal data class DesktopPlaylistSelection(val title: String, val songs: List<DesktopLocalSong>)

internal data class DesktopLocalGroupContents(val songs: List<DesktopLocalSong>, val customAlbum: DesktopCustomAlbum?)

private fun DesktopMediaIndex.groupTracks(route: DesktopLocalRoute, customAlbum: DesktopCustomAlbum?): List<DesktopLibraryTrack> =
    when (route) {
        is DesktopLocalRoute.Album -> tracks.filter { it.albumGroupKey() == route.key }.albumPlaybackOrder()
        is DesktopLocalRoute.CustomAlbum -> {
            val available = customAlbumTracks()
            customAlbum?.songs.orEmpty().mapNotNull(available::get)
        }
        is DesktopLocalRoute.Artist -> {
            val artist = artistKey(route.name)
            tracks.filter { track -> track.artists.any { artistKey(it) == artist } }
        }
        else -> emptyList()
    }

private fun DesktopMediaIndex.customAlbum(route: DesktopLocalRoute): DesktopCustomAlbum? =
    (route as? DesktopLocalRoute.CustomAlbum)?.let { album -> customAlbums.firstOrNull { it.id == album.id } }

private fun DesktopLibraryTrack.toLocalSong(favourites: Set<CatalogId>): DesktopLocalSong {
    val playback = request()
    val artwork = artworkPath?.let { java.io.File(it).toURI().toString() } ?: playback.artworkUrl
    return DesktopLocalSong(id, playback.copy(artworkUrl = artwork), albumMetadata()?.title, favorite || playback.catalogId() in favourites)
}

internal fun DesktopMediaIndex.deviceHistory(): List<DesktopRecentPlay> {
    val previous = tracks.mapNotNull { file -> file.lastPlayedAt?.let { DesktopRecentPlay(file.request(), it) } }
    return (recentPlays + previous).sortedByDescending { it.playedAt }.distinctBy { it.track.catalogId() }
}

private fun DesktopMediaIndex.historySongs(favourites: Set<CatalogId>): List<DesktopLocalSong> {
    val files = tracks.associateBy(DesktopLibraryTrack::playbackCatalogId)
    return deviceHistory().mapNotNull { play ->
        val id = play.track.catalogId()
        val song = files[id]?.toLocalSong(favourites)
            ?: play.track.takeIf { it.providerId.isExternalDesktopProvider() }?.catalogTrack()?.toLocalSong(favourite = id in favourites)
            ?: return@mapNotNull null
        song.copy(playedAt = play.playedAt)
    }
}

private fun DesktopMediaIndex.playlistSongs(playlistId: String, entries: List<PlaylistTrack>, favorites: Set<CatalogId>): List<DesktopLocalSong> {
    val filesById = tracks.associateBy { it.id }
    val filesBySource = tracks.filter { it.downloadedFrom != null }.associateBy { it.playbackCatalogId() }
    val downloadsById = tracks.filter { it.downloadedFrom != null }.associateBy { it.downloadedFrom?.id }
    return entries.mapNotNull { entry ->
        val saved = entry.toCatalogLocalSong(favorites)
        val file = filesById[entry.songId] ?: if (saved == null) downloadsById[entry.songId] else filesBySource[saved.track.catalogId()]
        val song = file?.toLocalSong(favorites) ?: saved?.takeIf { it.track.providerId.isExternalDesktopProvider() }
        song?.copy(playlistEntry = PlaylistEntryReference(playlistId, entry.entryId, entry.songId, entry.position),
            position = entry.position)
    }
}

internal data class DesktopLocalLibraryPage(
    val route: DesktopLocalRoute = DesktopLocalRoute.Collection(DesktopDestination.LOCAL_MUSIC),
    val title: String = "Local Music",
    val canGoBack: Boolean = false,
    val query: String = "",
    val songs: List<DesktopLocalSong> = emptyList(),
    val groups: List<DesktopLocalGroup> = emptyList(),
    val playlists: List<PlaylistSummary> = emptyList(),
    val media: DesktopMediaLibraryState = DesktopMediaLibraryState(),
    val message: String? = null,
    val customAlbum: DesktopCustomAlbum? = null,
    val detailFavorite: Boolean? = null,
    val albumSelection: DesktopPlaylistSelection? = null,
    val queueSongs: List<DesktopLocalSong> = emptyList(),
    val canGoForward: Boolean = false,
)

@OptIn(ExperimentalCoroutinesApi::class)
internal class DesktopLocalLibraryStateHolder(
    private val media: DesktopMediaLibrary,
    private val playlists: PlaylistRepository,
    private val writer: MusicLibraryWriter,
    dispatcher: CoroutineDispatcher = Dispatchers.Main,
) {
    private val scope = CoroutineScope(SupervisorJob() + dispatcher)
    private val navigation = MutableStateFlow(LocalNavigation(DesktopLocalRoute.Collection(DesktopDestination.LOCAL_MUSIC)))
    private val message = MutableStateFlow<String?>(null)
    val toolbarQuery = navigation.map { nav ->
        nav.query.takeIf { nav.route == DesktopLocalRoute.Collection(DesktopDestination.SEARCH) }.orEmpty()
    }.distinctUntilChanged()
    private val playlistData = combine(
        playlists.observePlaylists(PlaylistOrder.NAME, false),
        navigation.map { (it.route as? DesktopLocalRoute.Playlist)?.id }.distinctUntilChanged().flatMapLatest { id ->
            if (id == null) flowOf(emptyList()) else playlists.observePlaylistTracks(id)
        },
    ) { all, songs -> all.filter { it.isLocal } to songs }
    val state = combine(media.state, navigation, playlistData, message) { library, nav, playlist, error ->
        buildPage(library, nav, nav.query, playlist.first, playlist.second, error)
    }.flowOn(Dispatchers.Default).stateIn(scope, SharingStarted.WhileSubscribed(5_000), DesktopLocalLibraryPage())

    fun show(destination: DesktopDestination, search: String = "") {
        val target = DesktopLocalRoute.Collection(destination)
        val term = if (destination == DesktopDestination.SEARCH) search else ""
        if (navigation.value.route != target) open(target, term) else this.search(term)
        message.value = null
    }

    fun search(value: String) { navigation.update { it.copy(query = value) } }
    fun openGroup(route: DesktopLocalRoute) = open(route)
    fun groupContents(route: DesktopLocalRoute): DesktopLocalGroupContents {
        val index = media.state.value.index
        val album = index.customAlbum(route)
        val favorites = index.favoriteCatalogIds()
        return DesktopLocalGroupContents(index.groupTracks(route, album).map { it.toLocalSong(favorites) }, album)
    }

    private fun openCustomAlbum(id: String) {
        show(DesktopDestination.ALBUMS)
        open(DesktopLocalRoute.CustomAlbum(id))
    }
    fun openPlaylist(id: String) = open(DesktopLocalRoute.Playlist(id))
    fun usePlaylistSongs(id: String, use: (List<DesktopLocalSong>) -> Unit) = scope.launch {
        try {
            media.awaitReady()
            val entries = playlists.observePlaylistTracks(id).first()
            val index = media.state.value.index
            val songs = index.playlistSongs(id, entries, index.favoriteCatalogIds())
            if (songs.isEmpty()) message.value = "No songs in this playlist are available."
            else {
                message.value = null
                use(songs)
            }
        } catch (cancelled: CancellationException) { throw cancelled }
        catch (_: Exception) { message.value = "Couldn't load this playlist. Try again." }
    }
    fun openFolder(path: String) = open(DesktopLocalRoute.Folder(path))
    private fun open(route: DesktopLocalRoute, query: String = "") {
        val current = navigation.value
        navigation.value = LocalNavigation(route, current.history + current.route, query = query)
        message.value = null
    }
    fun goBack() {
        val current = navigation.value
        val previous = current.history.lastOrNull() ?: return
        navigation.value = LocalNavigation(previous, current.history.dropLast(1), listOf(current.route) + current.forward)
    }

    fun goForward() {
        val current = navigation.value
        val next = current.forward.firstOrNull() ?: return
        navigation.value = LocalNavigation(next, current.history + current.route, current.forward.drop(1))
    }

    fun createPlaylist(name: String) = action {
        val id = writer.createLocalPlaylist(name) ?: return@action false
        openPlaylist(id)
        true
    }
    fun renamePlaylist(id: String, name: String) = action { playlists.updatePlaylist(id, name, null) }
    fun deletePlaylist(id: String) = action {
        val removed = playlists.deletePlaylist(id)
        if (removed) {
            media.setPlaylistCover(localPlaylistCoverId(id), null).join()
            if (navigation.value.route == DesktopLocalRoute.Playlist(id)) goBack()
        }
        removed
    }
    suspend fun saveCustomAlbum(id: String?, title: String, songs: List<CatalogId>): Boolean {
        val saved = media.saveCustomAlbum(id, title, songs) ?: return false
        if (id == null) openCustomAlbum(saved)
        return true
    }

    fun deleteCustomAlbum(id: String) = scope.launch {
        try {
            media.deleteCustomAlbum(id)
            message.value = null
            if (navigation.value.route == DesktopLocalRoute.CustomAlbum(id)) goBack()
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            message.value = "Couldn't delete this album. Try again."
        }
    }

    suspend fun addToPlaylist(playlistId: String, songs: List<DesktopLocalSong>): Boolean =
        addSongs(songs) { playlistId }

    suspend fun createPlaylistAndAdd(name: String, songs: List<DesktopLocalSong>): Boolean =
        addSongs(songs) { writer.createLocalPlaylist(name) }

    private suspend fun addSongs(songs: List<DesktopLocalSong>, targetPlaylist: suspend () -> String?): Boolean {
        if (songs.isEmpty()) return false
        val catalogTracks = songs.mapNotNull(DesktopLocalSong::catalogPlaylistRecord)
        if (catalogTracks.isNotEmpty()) writer.saveTracks(catalogTracks)
        val playlistId = targetPlaylist() ?: return false
        return playlists.addSongs(playlistId, songs.map(DesktopLocalSong::libraryId))
    }

    fun setFavorite(song: DesktopLocalSong) {
        if (song.libraryId.startsWith(CATALOG_TRACK_PREFIX)) {
            media.setFavoriteTrack(song.track.catalogTrack(song.album), !song.favorite)
        } else {
            media.setFavorite(song.libraryId, !song.favorite)
        }
    }
    fun setGroupFavorite(route: DesktopLocalRoute, favorite: Boolean) {
        when (route) {
            is DesktopLocalRoute.Album -> media.setFavoriteLocalAlbum(route.key, favorite)
            is DesktopLocalRoute.CustomAlbum -> media.setFavoriteLocalAlbum(customAlbumKey(route.id), favorite)
            is DesktopLocalRoute.Artist -> media.setFavoriteArtist(route.name, favorite)
            else -> Unit
        }
    }
    fun removeSong(entry: PlaylistEntryReference) = action { playlists.removePlaylistSong(entry); true }
    fun moveSong(id: String, from: Int, to: Int) = action { playlists.movePlaylistSong(id, from, to); true }
    private fun action(block: suspend () -> Boolean) = scope.launch {
        try { message.value = if (block()) null else "Couldn't update your playlist. Try again." }
        catch (cancelled: CancellationException) { throw cancelled }
        catch (_: Exception) { message.value = "Couldn't update your playlist. Try again." }
    }

    fun close() = scope.cancel()

    private fun buildPage(media: DesktopMediaLibraryState, nav: LocalNavigation, query: String, playlists: List<PlaylistSummary>, entries: List<PlaylistTrack>, error: String?): DesktopLocalLibraryPage {
        val all = media.index.tracks
        val collection = (nav.route as? DesktopLocalRoute.Collection)?.destination
        val customAlbum = media.index.customAlbum(nav.route)
        val favorites = media.index.favoriteCatalogIds()
        val rootSongs = when (val route = nav.route) {
            is DesktopLocalRoute.Album, is DesktopLocalRoute.CustomAlbum, is DesktopLocalRoute.Artist ->
                media.index.groupTracks(route, customAlbum)
            is DesktopLocalRoute.Playlist -> emptyList()
            is DesktopLocalRoute.Folder -> all.filter { java.nio.file.Path.of(it.filePath).startsWith(java.nio.file.Path.of(route.path)) }
            is DesktopLocalRoute.Collection -> when (route.destination) {
                DesktopDestination.HISTORY, DesktopDestination.ALBUMS, DesktopDestination.ARTISTS, DesktopDestination.CHARTS -> emptyList()
                DesktopDestination.LIKED -> all.filter { it.favorite || it.playbackCatalogId() in favorites }
                DesktopDestination.DOWNLOADS -> all.filter { it.downloadedFrom != null }
                DesktopDestination.LIBRARY -> all.sortedByDescending { it.addedAt }
                else -> all.sortedBy { it.title.lowercase() }
            }
        }
        val songs = if (collection == DesktopDestination.HISTORY) {
            media.index.historySongs(favorites)
        } else if (nav.route is DesktopLocalRoute.Playlist) {
            media.index.playlistSongs(nav.route.id, entries, favorites)
        } else {
            val localSongs = rootSongs.map { it.toLocalSong(favorites) }
            if (collection == DesktopDestination.LIKED || collection == DesktopDestination.SONGS) {
                (media.index.favoriteTracks.filter { it.id.providerId.isExternalDesktopProvider() }.map { it.toLocalSong(favourite = true) } + localSongs)
                    .distinctBy { it.track.catalogId() }
            } else localSongs
        }
        val filtered = songs.filter { query.isBlank() || "${it.track.title} ${it.track.artists.joinToString()} ${it.album.orEmpty()}".contains(query, true) }
        val groups = when (collection) {
            DesktopDestination.ALBUMS -> media.index.albumGroups()
            DesktopDestination.ARTISTS -> media.index.artistGroups()
            else -> emptyList()
        }.filter { query.isBlank() || "${it.title} ${it.subtitle}".contains(query, true) }
            .sortedWith(compareByDescending<DesktopLocalGroup> { it.favorite }.thenBy { it.title.lowercase() })
        val title = when (val route = nav.route) {
            is DesktopLocalRoute.Album -> rootSongs.firstOrNull()?.albumMetadata()?.title ?: "Album"
            is DesktopLocalRoute.CustomAlbum -> customAlbum?.title ?: "Album"
            is DesktopLocalRoute.Artist -> route.name
            is DesktopLocalRoute.Playlist -> playlists.firstOrNull { it.id == route.id }?.name ?: "Playlist"
            is DesktopLocalRoute.Folder -> java.io.File(route.path).name.ifBlank { route.path }
            is DesktopLocalRoute.Collection -> route.destination.title
        }
        val detailFavorite = when (val route = nav.route) {
            is DesktopLocalRoute.Album -> media.index.isAlbumFavorite(route.key, rootSongs)
            is DesktopLocalRoute.CustomAlbum -> customAlbum?.let { customAlbumKey(it.id) in media.index.favoriteLocalAlbumKeys }
            is DesktopLocalRoute.Artist -> artistKey(route.name) in media.index.favoriteArtistKeys
            else -> null
        }
        val albumSelection = when (nav.route) {
            is DesktopLocalRoute.Album, is DesktopLocalRoute.CustomAlbum -> DesktopPlaylistSelection(title, songs)
            else -> null
        }
        val queueSongs = if (albumSelection != null || nav.route is DesktopLocalRoute.Playlist) songs else emptyList()
        return DesktopLocalLibraryPage(nav.route, title, nav.history.isNotEmpty(), query, filtered, groups,
            playlists, media, error, customAlbum, detailFavorite, albumSelection, queueSongs, nav.forward.isNotEmpty())
    }
}
