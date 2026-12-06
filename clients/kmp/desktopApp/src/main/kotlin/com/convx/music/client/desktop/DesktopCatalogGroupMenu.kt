package com.convx.music.client.desktop

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.convx.music.catalog.CatalogEntry
import com.convx.music.catalog.CatalogResult
import com.convx.music.catalog.MusicCatalogRepository
import com.convx.music.playback.PlaybackAlbum
import com.convx.music.playback.PlaybackRequestTrack
import com.music.innertube.InnertubeRepository
import dev.nucleusframework.macoscompose.components.DropdownMenu
import dev.nucleusframework.macoscompose.components.DropdownMenuItem
import dev.nucleusframework.macoscompose.components.SmallDialog
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import org.koin.compose.koinInject
import java.awt.Toolkit
import java.awt.datatransfer.StringSelection

internal class DesktopCatalogGroupActions(
    val signedIn: Boolean,
    val open: (CatalogEntry) -> Unit,
    val signIn: () -> Unit,
    val addAlbumToPlaylist: (CatalogEntry.Album, List<CatalogEntry.Track>) -> Unit,
)

@Composable
internal fun DesktopGroupMenuItem(label: String, dismiss: () -> Unit, enabled: Boolean = true, onClick: () -> Unit) {
    DropdownMenuItem(enabled = enabled, onClick = { dismiss(); onClick() }) { Text(label) }
}

@Composable
internal fun DesktopCatalogGroupMenu(
    entry: CatalogEntry,
    actions: DesktopCatalogGroupActions,
    modifier: Modifier = Modifier,
    content: @Composable ((() -> Unit)?) -> Unit,
) {
    if (entry !is CatalogEntry.Album && entry !is CatalogEntry.Artist) {
        content(null)
        return
    }
    var expanded by remember(entry.id) { mutableStateOf(false) }
    var about by remember(entry.id) { mutableStateOf<CatalogEntry.Artist?>(null) }
    var updatingFollow by remember(entry.id) { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val dismiss = { expanded = false }
    Box(modifier) {
        content { expanded = true }
        DropdownMenu(expanded, dismiss) {
            if (!expanded) return@DropdownMenu
            val catalog: MusicCatalogRepository = koinInject()
            val player: DesktopMusicController = koinInject()
            val playback by player.playbackSnapshot.collectAsState()
            var group by remember(entry.id) { mutableStateOf<CatalogGroupContents?>(null) }
            var loading by remember(entry.id) { mutableStateOf(true) }
            LaunchedEffect(entry.id) {
                group = catalogMenuLookup { catalog.groupMenuContents(entry) }
                loading = false
            }
            val tracks = group?.tracks.orEmpty()
            val playTracks = remember(tracks) { tracks.distinctBy { it.id } }
            val playing = playback.isPlaying && playback.track?.let { current ->
                playTracks.any { it.id.value == current.id && it.id.providerId == current.providerId }
            } == true
            DesktopGroupMenuItem(if (playing) "Pause" else "Play", dismiss, playTracks.isNotEmpty()) {
                player.playCatalogSelection(playTracks, shuffle = false)
            }
            if (entry is CatalogEntry.Album) {
                val album = group?.entry as? CatalogEntry.Album ?: entry
                val media: DesktopMediaLibrary = koinInject()
                val downloads: DesktopDownloadManager = koinInject()
                val library by media.state.collectAsState()
                val favorite = library.index.favoriteAlbums.any { it.id == entry.id }
                DesktopGroupMenuItem("Shuffle", dismiss, playTracks.isNotEmpty()) {
                    player.playCatalogSelection(playTracks, shuffle = true)
                }
                DesktopGroupMenuItem(if (favorite) "Remove favourite" else "Favourite album", dismiss) {
                    media.setFavoriteAlbum(album, !favorite)
                }
                DesktopGroupMenuItem("Add to Playlist…", dismiss, tracks.isNotEmpty()) { actions.addAlbumToPlaylist(album, tracks) }
                val requests = remember(playTracks) { playTracks.map { it.playbackRequest() } }
                DesktopGroupMenuItem("Download", dismiss, requests.isNotEmpty()) { downloads.enqueueCatalogGroup(album, requests) }
                DesktopGroupMenuItem("Add to queue", dismiss, requests.isNotEmpty()) { player.appendQueue(requests) }
                DesktopGroupMenuItem("Copy link", dismiss) { album.copyMusicLink() }
            } else if (entry is CatalogEntry.Artist) {
                val artist = group?.entry as? CatalogEntry.Artist
                DesktopGroupMenuItem("About ${entry.title}", dismiss, artist != null) { about = artist }
                val innertube: InnertubeRepository = koinInject()
                var following by remember(entry.id, actions.signedIn) { mutableStateOf<Boolean?>(null) }
                var followFailed by remember(entry.id, actions.signedIn) { mutableStateOf(false) }
                LaunchedEffect(entry.id, actions.signedIn) {
                    if (actions.signedIn) {
                        following = catalogMenuLookup { catalog.artistFollowing(entry.id) }
                        followFailed = following == null
                    }
                }
                DropdownMenuItem(enabled = !updatingFollow && (!actions.signedIn || following != null), onClick = {
                    if (!actions.signedIn) {
                        dismiss()
                        actions.signIn()
                    } else if (!updatingFollow) {
                        val follow = following != true
                        updatingFollow = true
                        scope.launch {
                            try {
                                followFailed = catalogMenuLookup { innertube.setArtistFollowing(entry.id, follow) } != true
                                if (!followFailed) {
                                    following = follow
                                    dismiss()
                                }
                            } finally {
                                updatingFollow = false
                            }
                        }
                    }
                }) {
                    Text(if (following == true) "Remove artist from favorites" else "Favorite artist")
                }
                if (followFailed) Text("Couldn't update or check this artist. Reopen the menu to try again.", fontSize = 12.sp)
            }
            if (loading) Text("Loading…", fontSize = 12.sp)
            else if (group == null) Text("Couldn't load ${entry.title}. Reopen the menu to try again.", fontSize = 12.sp, maxLines = 2)
        }
    }
    about?.let { artist ->
        val close = { about = null }
        SmallDialog(visible = true, onDismissRequest = close, title = "About ${artist.title}",
            confirmText = "Done", onConfirm = close, cancelText = null) {
            Box(Modifier.heightIn(max = 340.dp).verticalScroll(rememberScrollState())) {
                Text(artist.description?.takeIf { it.isNotBlank() } ?: "No artist information available.")
            }
        }
    }
}

private data class CatalogGroupContents(val entry: CatalogEntry, val tracks: List<CatalogEntry.Track>)

private suspend fun MusicCatalogRepository.groupMenuContents(entry: CatalogEntry): CatalogGroupContents? = when (entry) {
    is CatalogEntry.Album -> (album(entry.id) as? CatalogResult.Success)?.value?.let { CatalogGroupContents(it.album, it.tracks) }
    is CatalogEntry.Artist -> (artist(entry.id) as? CatalogResult.Success)?.value?.let { page ->
        CatalogGroupContents(page.artist, page.sections.flatMap { it.entries.filterIsInstance<CatalogEntry.Track>() })
    }
    else -> null
}

private suspend fun <T> catalogMenuLookup(load: suspend () -> T?): T? = try {
    withTimeoutOrNull(12_000) { withContext(Dispatchers.IO) { load() } }
} catch (cancelled: CancellationException) {
    throw cancelled
} catch (_: Exception) {
    null
}

internal fun DesktopDownloadManager.enqueueCatalogGroup(entry: CatalogEntry, tracks: List<PlaybackRequestTrack>) {
    val album = (entry as? CatalogEntry.Album)?.let { PlaybackAlbum(it.title, it.id.value) }
    enqueue(tracks.map { it.copy(album = album ?: it.album) })
}

internal fun CatalogEntry.copyMusicLink() {
    val link = when (this) {
        is CatalogEntry.Album -> "https://music.youtube.com/browse/${id.value}"
        is CatalogEntry.Playlist -> "https://music.youtube.com/playlist?list=${id.value}"
        else -> "https://music.youtube.com"
    }
    Toolkit.getDefaultToolkit().systemClipboard.setContents(StringSelection(link), null)
}
