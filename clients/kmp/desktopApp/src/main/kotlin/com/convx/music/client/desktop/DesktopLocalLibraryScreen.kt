package com.convx.music.client.desktop

import dev.nucleusframework.macoscompose.components.DropdownMenu
import dev.nucleusframework.macoscompose.components.PushButton
import dev.nucleusframework.macoscompose.components.PushButtonStyle
import dev.nucleusframework.macoscompose.components.SmallDialog as NucleusDialog
import dev.nucleusframework.macoscompose.components.TextField as NucleusTextField

import androidx.compose.animation.togetherWith
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import com.convx.music.catalog.CatalogId
import com.convx.music.catalog.presentation.RemoteArtwork
import com.convx.music.library.PlaylistSummary
import com.convx.music.playback.presentation.PlaybackSettingsStateHolder
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import org.koin.compose.koinInject
import java.awt.EventQueue
import java.awt.KeyboardFocusManager
import java.io.File
import java.time.LocalDate
import javax.swing.JFileChooser

@Composable
internal fun DesktopLocalLibraryScreen(
    holder: DesktopLocalLibraryStateHolder,
    onLibraryDialog: (DesktopLibraryDialog) -> Unit,
    modifier: Modifier = Modifier,
    showSearchHeader: Boolean = true,
    topInset: Dp = 0.dp,
) {
    val palette = desktopPalette()
    val page by holder.state.collectAsState()
    val media: DesktopMediaLibrary = koinInject()
    val downloads: DesktopDownloadManager = koinInject()
    val player: DesktopMusicController = koinInject()
    val now by remember(player) {
        player.playbackSnapshot.map { snapshot ->
            DesktopLocalNow(snapshot.track?.let { CatalogId(it.providerId, it.id) }, snapshot.isPlaying)
        }.distinctUntilChanged()
    }.collectAsState(DesktopLocalNow())
    var playlistName by remember { mutableStateOf<String?>(null) }
    var renaming by remember { mutableStateOf(false) }
    var deletingPlaylist by remember { mutableStateOf(false) }
    var deletingDownload by remember { mutableStateOf<DesktopDownload?>(null) }
    var chartCategory by remember { mutableStateOf(0) }
    var chartPeriod by remember { mutableStateOf(DesktopListeningPeriod.ALL_TIME) }
    val playlistId = (page.route as? DesktopLocalRoute.Playlist)?.id
    fun play(index: Int, shuffle: Boolean = false) = player.playLocalSongs(page.songs, shuffle, index)
    val reduced = LocalDesktopReducedMotion.current
    androidx.compose.animation.AnimatedContent(targetState = page, contentKey = { it.route },
        transitionSpec = {
            val direction = if (targetState.canGoBack) 1 else -1
            (androidx.compose.animation.fadeIn(androidx.compose.animation.core.tween(if (reduced) 0 else 180)) +
                androidx.compose.animation.slideInHorizontally(androidx.compose.animation.core.tween(if (reduced) 0 else 220)) { if (reduced) 0 else direction * 24 })
                .togetherWith(androidx.compose.animation.fadeOut(androidx.compose.animation.core.tween(if (reduced) 0 else 100))).using(null)
        }, modifier = modifier, label = "Local library navigation") { page ->
    val list = rememberLazyListState()
    val collection = (page.route as? DesktopLocalRoute.Collection)?.destination
    val detail = page.route !is DesktopLocalRoute.Collection
    val stats = if (collection == DesktopDestination.CHARTS) {
        val index = page.media.index
        val today = LocalDate.now()
        remember(index.tracks, index.customAlbums, index.listeningDays, chartPeriod, today) {
            index.listeningStats(chartPeriod, today)
        }
    } else null
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val columns = libraryGridColumns(maxWidth - 80.dp)
        LazyColumn(state = list, modifier = Modifier.fillMaxSize(), contentPadding = PaddingValues(40.dp, topInset + 24.dp, 40.dp, 112.dp),
            verticalArrangement = Arrangement.spacedBy(2.dp)) {
            if (showSearchHeader && !detail) item(key = "header") {
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Text(page.title, modifier = Modifier.weight(1f), fontSize = 32.sp, fontWeight = FontWeight.Bold, maxLines = 2, overflow = TextOverflow.Ellipsis)
                    if (collection == DesktopDestination.PLAYLISTS) MediaButton("New playlist") { playlistName = ""; renaming = false }
                    if (collection == DesktopDestination.LOCAL_MUSIC || collection == DesktopDestination.HOME) MediaButton("Add music folder") { chooseMediaFolder(media::addFolder) }
                    if (collection == DesktopDestination.DOWNLOADS) MediaButton("Choose folder") { chooseMediaFolder(downloads::setDirectory) }
                }
            }
            if (showSearchHeader && collection !in listOf(DesktopDestination.DOWNLOADS, DesktopDestination.CHARTS)) item(key = "search") {
                SearchField(page.query, holder::search, Modifier.fillMaxWidth())
            }
            if (detail) item(key = "detail") {
                Row(Modifier.fillMaxWidth().padding(top = 12.dp, bottom = 30.dp), horizontalArrangement = Arrangement.spacedBy(34.dp), verticalAlignment = Alignment.CenterVertically) {
                     if (playlistId != null) DesktopLocalPlaylistCover(playlistId, Modifier.size(240.dp))
                     else LocalCover(page.songs.firstNotNullOfOrNull { it.track.artworkUrl }, Modifier.size(240.dp), circle = page.route is DesktopLocalRoute.Artist)
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(16.dp)) {
                        Text(page.title, fontSize = 26.sp, fontWeight = FontWeight.Bold, lineHeight = 30.sp, maxLines = 3, overflow = TextOverflow.Ellipsis)
                        Text("${page.songs.size} songs", color = palette.muted, fontSize = 13.sp)
                        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                              MediaButton("Play", enabled = page.songs.isNotEmpty(), filled = true) { play(0) }
                              MediaButton("Shuffle", enabled = page.songs.isNotEmpty()) { play(0, true) }
                               page.detailFavorite?.let { favorite ->
                                    MediaButton(localGroupFavoriteLabel(page.route, favorite)) {
                                       holder.setGroupFavorite(page.route, !favorite)
                                   }
                                }
                         }
                          page.albumSelection?.let { album ->
                              MediaButton("Add to Playlist…", enabled = album.songs.isNotEmpty()) {
                                  onLibraryDialog(DesktopLibraryDialog.AddToPlaylist(album))
                              }
                         }
                          if (playlistId != null) Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                             MediaButton("Rename") { playlistName = page.title; renaming = true }
                             MediaButton("Delete") { deletingPlaylist = true }
                         }
                         if (playlistId != null) {
                             val id = localPlaylistCoverId(playlistId)
                             val cover = rememberPlaylistCover(id)
                             Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                                 MediaButton("Choose cover…") {
                                     chooseMediaFile("Choose playlist cover", playlistCoverFormats) { media.setPlaylistCover(id, it) }
                                 }
                                 if (cover != null) MediaButton("Use automatic cover") { media.setPlaylistCover(id, null) }
                             }
                         }
                         page.customAlbum?.let { album ->
                             Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                                  MediaButton("Edit album") { onLibraryDialog(DesktopLibraryDialog.EditAlbum(album)) }
                                  MediaButton("Delete album") { onLibraryDialog(DesktopLibraryDialog.DeleteAlbum(album)) }
                             }
                         }
                    }
                }
            }
            if (page.media.scanning) item(key = "scan") {
                Text("Scanning music · ${page.media.scannedFiles} / ${page.media.totalFiles}", color = palette.muted, fontSize = 13.sp)
            }
            (page.message ?: page.media.message)?.let { message -> item(key = "message") { Text(message, color = palette.muted, fontSize = 13.sp) } }
            if (collection == DesktopDestination.LOCAL_MUSIC) {
                item(key = "folders-title") { Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    Text("Music folders", fontSize = 20.sp, fontWeight = FontWeight.Bold, modifier = Modifier.weight(1f))
                    MediaButton("Rescan", enabled = !page.media.scanning, onClick = media::rescan)
                } }
                itemsIndexed(page.media.index.folders, key = { _, folder -> "folder:$folder" }) { _, folder ->
                    Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp))
                        .desktopInteractive(scale = 1f, hoverColor = palette.foreground.copy(alpha = .03f)) { holder.openFolder(folder) }
                        .padding(horizontal = 12.dp, vertical = 14.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        DesktopGlyph(DesktopGlyphKind.FOLDER, palette.muted, 22.dp)
                        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            Text(File(folder).name.ifBlank { folder }, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
                            Text(folder, color = palette.muted, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        }
                        MediaButton("Remove") { media.removeFolder(folder) }
                    }
                }
                item(key = "tracks-title") { Text("Songs on this device", fontSize = 20.sp, fontWeight = FontWeight.Bold, modifier = Modifier.padding(top = 16.dp)) }
            }
            if (collection == DesktopDestination.CHARTS) {
                stats?.let { listeningChartItems(it, chartPeriod, { chartPeriod = it }, chartCategory) { chartCategory = it } }
            } else if (collection == DesktopDestination.DOWNLOADS) {
                item(key = "download-actions") { Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    MediaButton("Resume all", onClick = downloads::resumeAll)
                    MediaButton("Pause all", onClick = downloads::pauseAll)
                    val folder = page.media.index.downloadDirectory ?: File(System.getProperty("user.home"), "Music/Convx/Downloads").path
                     Text(folder, color = palette.muted, fontSize = 12.sp, modifier = Modifier.weight(1f))
                 } }
                 if (page.media.index.downloads.isEmpty()) item(key = "empty-downloads") {
                     Text("Choose Download from a song's menu to listen offline.", color = palette.muted, fontSize = 15.sp)
                }
                itemsIndexed(page.media.index.downloads, key = { _, item -> DesktopDownloadManager.key(item.track) }) { _, download ->
                    DownloadRow(download, { downloads.pause(DesktopDownloadManager.key(download.track)) },
                        { downloads.resume(DesktopDownloadManager.key(download.track)) }, { deletingDownload = download },
                        { player.playTrack(download.track) })
                }
            } else if (collection == DesktopDestination.HOME && page.query.isBlank()) {
                val tracks = page.media.index.tracks
                val shelves = listOf("Recently Added" to tracks.sortedByDescending { it.addedAt }.take(20),
                    "Listen Again" to tracks.filter { it.lastPlayedAt != null }.sortedByDescending { it.lastPlayedAt }.take(20),
                    "Your Favorites" to tracks.filter { it.favorite }.take(20),
                    "Most Played" to tracks.filter { it.playCount > 0 }.sortedByDescending { it.playCount }.take(20))
                shelves.filter { it.second.isNotEmpty() }.forEach { (title, songs) -> item(key = "shelf:$title") {
                    Column(Modifier.padding(top = 18.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
                        Text(title, fontSize = 22.sp, fontWeight = FontWeight.Bold)
                        LazyRow(horizontalArrangement = Arrangement.spacedBy(18.dp)) {
                            itemsIndexed(songs, key = { _, track -> track.id }) { index, track ->
                                LocalArtworkCard(track.title, track.artists.joinToString(), track.artworkPath) { player.playQueue(songs.map { it.request() }, index) }
                            }
                        }
                    }
                } }
                if (tracks.isEmpty()) item(key = "empty-home") { EmptyMusicLibrary(media) }
            } else if (collection == DesktopDestination.ALBUMS) {
                 desktopAlbumShelves(page.media.index, page.groups, holder, columns, onLibraryDialog)
            } else if (collection == DesktopDestination.ARTISTS) {
                 desktopArtistShelves(page.groups, holder, columns, onLibraryDialog)
                if (page.groups.isEmpty() && page.query.isBlank()) item(key = "empty-artists") { EmptyMusicLibrary(media) }
            } else if (collection == DesktopDestination.PLAYLISTS) {
                item(key = "playlists") {
                    LazyRow(horizontalArrangement = Arrangement.spacedBy(18.dp)) {
                         itemsIndexed(page.playlists, key = { _, playlist -> playlist.id }) { _, playlist ->
                             LocalArtworkCard(playlist.name, "${playlist.songCount} songs", playlist.artworkUrls.firstOrNull(),
                                 playlistId = playlist.id) { holder.openPlaylist(playlist.id) }
                         }
                    }
                }
                 if (page.playlists.isEmpty()) item(key = "empty-playlists") { Text("Create a playlist on this PC, then add songs from Search or your library.", color = palette.muted, fontSize = 15.sp) }
            } else {
                if (page.songs.isEmpty()) item(key = "empty-songs") {
                      when {
                          page.route is DesktopLocalRoute.CustomAlbum -> Text("No songs in this album are currently available.", color = palette.muted, fontSize = 14.sp)
                          detail -> Text("No songs here yet. Use Add to Playlist from a song's menu.", color = palette.muted, fontSize = 14.sp)
                          collection == DesktopDestination.LIKED -> Text("No favourite songs yet. Use the star next to a song.", color = palette.muted, fontSize = 15.sp)
                          collection == DesktopDestination.HISTORY -> Text("Play a song to start your listening history.", color = palette.muted, fontSize = 15.sp)
                         else -> EmptyMusicLibrary(media)
                     }
                }
                 itemsIndexed(page.songs, key = { index, song -> "${song.playlistEntry?.id ?: song.libraryId}:$index" }) { index, song ->
                      LocalSongRow(song, index, now, { play(index) }, { holder.setFavorite(song) },
                          { onLibraryDialog(DesktopLibraryDialog.AddToPlaylist(DesktopPlaylistSelection(song.track.title, listOf(song)))) },
                        onRemove = song.playlistEntry?.let { { holder.removeSong(it) } },
                        onMoveUp = if (playlistId != null && page.query.isBlank() && index > 0) ({ holder.moveSong(playlistId, song.position, page.songs[index - 1].position) }) else null,
                        onMoveDown = if (playlistId != null && page.query.isBlank() && index < page.songs.lastIndex) ({ holder.moveSong(playlistId, song.position, page.songs[index + 1].position) }) else null)
                }
            }
        }
        VerticalScrollbar(rememberScrollbarAdapter(list), Modifier.align(Alignment.CenterEnd).fillMaxHeight().padding(end = 8.dp),
            style = ScrollbarStyle(16.dp, 6.dp, RoundedCornerShape(3.dp), 120, palette.foreground.copy(alpha = 0.16f), palette.foreground.copy(alpha = 0.34f)))
    }
    }
    playlistName?.let { initial -> MediaTextDialog(if (renaming) "Rename playlist" else "New playlist", initial, { playlistName = null }) { name ->
        if (renaming && playlistId != null) holder.renamePlaylist(playlistId, name) else holder.createPlaylist(name)
        playlistName = null
    } }
    if (deletingPlaylist && playlistId != null) MediaConfirmDialog("Delete ${page.title}?", "This removes the playlist. Your music files stay on disk.", { deletingPlaylist = false }) {
        holder.deletePlaylist(playlistId); deletingPlaylist = false
    }
    deletingDownload?.let { download -> MediaConfirmDialog("Delete download?", "The offline copy of ${download.track.title} will be removed from disk.", { deletingDownload = null }) {
        downloads.remove(DesktopDownloadManager.key(download.track), deleteFile = true); deletingDownload = null
    } }
}

internal sealed interface DesktopLibraryDialog {
    data class AddToPlaylist(val selection: DesktopPlaylistSelection) : DesktopLibraryDialog
    data class EditAlbum(val album: DesktopCustomAlbum) : DesktopLibraryDialog
    data class DeleteAlbum(val album: DesktopCustomAlbum) : DesktopLibraryDialog
}

@Composable
internal fun DesktopLibraryDialogContent(
    dialog: DesktopLibraryDialog,
    holder: DesktopLocalLibraryStateHolder,
    index: DesktopMediaIndex,
    playlists: List<PlaylistSummary>,
    onDismiss: () -> Unit,
) {
    when (dialog) {
        is DesktopLibraryDialog.AddToPlaylist -> LocalPlaylistPicker(playlists, dialog.selection.title, onDismiss,
            onSelect = { holder.addToPlaylist(it, dialog.selection.songs) },
            onCreate = { holder.createPlaylistAndAdd(it, dialog.selection.songs) })
        is DesktopLibraryDialog.EditAlbum -> EditCustomAlbumDialog(dialog.album, index, onDismiss) { title, songs ->
            holder.saveCustomAlbum(dialog.album.id, title, songs)
        }
        is DesktopLibraryDialog.DeleteAlbum -> MediaConfirmDialog("Delete ${dialog.album.title}?",
            "This removes the album. Your music files stay on disk.", onDismiss) {
            holder.deleteCustomAlbum(dialog.album.id)
            onDismiss()
        }
    }
}

private data class DesktopLocalNow(val id: CatalogId? = null, val playing: Boolean = false)

private fun DesktopMusicController.playLocalSongs(songs: List<DesktopLocalSong>, shuffle: Boolean, index: Int = 0) {
    if (songs.isEmpty()) return
    if (shuffle) setShuffleEnabled(true)
    playQueue(songs.map { it.track }, if (shuffle) songs.indices.random() else index.coerceIn(songs.indices))
}

private fun localGroupFavoriteLabel(route: DesktopLocalRoute, favorite: Boolean): String = when {
    favorite -> "Remove favourite"
    route is DesktopLocalRoute.Artist -> "Favourite artist"
    else -> "Favourite album"
}

internal fun libraryGridColumns(width: Dp) = ((width + 18.dp) / 198.dp).toInt().coerceAtLeast(1)

internal fun LazyListScope.desktopAlbumShelves(
    index: DesktopMediaIndex,
    groups: List<DesktopLocalGroup>,
    holder: DesktopLocalLibraryStateHolder,
    columns: Int,
    onLibraryDialog: (DesktopLibraryDialog) -> Unit,
    catalogActions: DesktopCatalogGroupActions? = null,
) {
    val (favorites, other) = groups.partition { it.favorite }
    val (custom, automatic) = other.partition { it.route is DesktopLocalRoute.CustomAlbum }
    val catalogFavorites = if (catalogActions != null) index.favoriteAlbums else emptyList()
    item(key = "favourite-albums-heading") {
        Text("Favourite albums", fontSize = 20.sp, fontWeight = FontWeight.Bold, modifier = Modifier.padding(vertical = 14.dp))
    }
    if (favorites.isEmpty() && catalogFavorites.isEmpty()) {
        item(key = "empty-favourite-albums") {
            Text("Star an album to pin it here.", color = DesktopMuted, fontSize = 13.sp)
        }
    }
    libraryGrid("favourite-albums", favorites, columns) { album, modifier -> LocalGroupCard(album, holder, onLibraryDialog, modifier) }
    if (catalogActions != null) {
        libraryGrid("catalog-favourite-albums", catalogFavorites, columns) { album, modifier ->
            val media: DesktopMediaLibrary = koinInject()
            DesktopCatalogGroupMenu(album, catalogActions, modifier) { onContextMenu ->
                LocalArtworkCard(album.title, album.artists.joinToString { it.name }, album.artworkUrls.firstOrNull(),
                    favorite = true, onFavorite = { media.setFavoriteAlbum(album, false) },
                    modifier = Modifier.fillMaxWidth(), onContextMenu = onContextMenu) { catalogActions.open(album) }
            }
        }
    }
    item(key = "my-albums-heading") {
        var creating by remember { mutableStateOf(false) }
        Row(Modifier.fillMaxWidth().padding(vertical = 14.dp), verticalAlignment = Alignment.CenterVertically) {
            Text("My albums", Modifier.weight(1f), fontSize = 20.sp, fontWeight = FontWeight.Bold)
            MediaButton("New album") { creating = true }
        }
        if (creating) EditCustomAlbumDialog(null, index, onDismiss = { creating = false }) { title, songs ->
            holder.saveCustomAlbum(null, title, songs)
        }
    }
    libraryGrid("my-albums", custom, columns) { album, modifier -> LocalGroupCard(album, holder, onLibraryDialog, modifier) }
    if (automatic.isNotEmpty()) {
        item(key = "automatic-albums-heading") {
            Text("From your music", fontSize = 20.sp, fontWeight = FontWeight.Bold, modifier = Modifier.padding(vertical = 14.dp))
        }
        libraryGrid("automatic-albums", automatic, columns) { album, modifier -> LocalGroupCard(album, holder, onLibraryDialog, modifier) }
    }
}

internal fun LazyListScope.desktopArtistShelves(
    groups: List<DesktopLocalGroup>,
    holder: DesktopLocalLibraryStateHolder,
    columns: Int,
    onLibraryDialog: (DesktopLibraryDialog) -> Unit,
) {
    val (favorites, other) = groups.partition { it.favorite }
    item(key = "favourite-artists-heading") {
        Text("Favourite artists", fontSize = 20.sp, fontWeight = FontWeight.Bold, modifier = Modifier.padding(vertical = 14.dp))
    }
    if (favorites.isEmpty()) {
        item(key = "empty-favourite-artists") {
            Text("Star an artist to pin them here.", color = DesktopMuted, fontSize = 13.sp)
        }
    }
    libraryGrid("favourite-artists", favorites, columns) { artist, modifier -> LocalGroupCard(artist, holder, onLibraryDialog, modifier) }
    if (other.isNotEmpty()) {
        item(key = "other-artists-heading") {
            Text("From your music", fontSize = 20.sp, fontWeight = FontWeight.Bold, modifier = Modifier.padding(vertical = 14.dp))
        }
        libraryGrid("other-artists", other, columns) { artist, modifier -> LocalGroupCard(artist, holder, onLibraryDialog, modifier) }
    }
}

private fun <T> LazyListScope.libraryGrid(
    section: String, cards: List<T>, columns: Int, content: @Composable (T, Modifier) -> Unit,
) {
    itemsIndexed(cards.chunked(columns), key = { row, _ -> "$section:$row" }) { _, row ->
        Row(Modifier.fillMaxWidth().padding(bottom = 14.dp), horizontalArrangement = Arrangement.spacedBy(18.dp)) {
            row.forEach { card -> content(card, Modifier.weight(1f)) }
            repeat(columns - row.size) { Spacer(Modifier.weight(1f)) }
        }
    }
}

@Composable
private fun LocalGroupCard(
    group: DesktopLocalGroup,
    holder: DesktopLocalLibraryStateHolder,
    onLibraryDialog: (DesktopLibraryDialog) -> Unit,
    modifier: Modifier,
) {
    val player: DesktopMusicController = koinInject()
    var menu by remember(group.route) { mutableStateOf(false) }
    val dismiss = { menu = false }
    val favorite = { holder.setGroupFavorite(group.route, !group.favorite) }
    Box(modifier) {
        LocalArtworkCard(group.title, group.subtitle, group.artwork, circle = group.route is DesktopLocalRoute.Artist,
            favorite = group.favorite, onFavorite = favorite, modifier = Modifier.fillMaxWidth(),
            onContextMenu = { menu = true }) { holder.openGroup(group.route) }
        DropdownMenu(menu, dismiss) {
            if (!menu) return@DropdownMenu
            val groupContents = remember(group.route) { holder.groupContents(group.route) }
            val available = groupContents.songs.isNotEmpty()
            DesktopGroupMenuItem("Play", dismiss, available) { player.playLocalSongs(groupContents.songs, shuffle = false) }
            DesktopGroupMenuItem("Shuffle", dismiss, available) { player.playLocalSongs(groupContents.songs, shuffle = true) }
            DesktopGroupMenuItem(localGroupFavoriteLabel(group.route, group.favorite), dismiss, onClick = favorite)
            if (group.route !is DesktopLocalRoute.Artist) {
                DesktopGroupMenuItem("Add to Playlist…", dismiss, available) {
                    onLibraryDialog(DesktopLibraryDialog.AddToPlaylist(DesktopPlaylistSelection(group.title, groupContents.songs)))
                }
            }
            groupContents.customAlbum?.let { album ->
                DesktopGroupMenuItem("Edit album", dismiss) { onLibraryDialog(DesktopLibraryDialog.EditAlbum(album)) }
                DesktopGroupMenuItem("Delete album", dismiss) { onLibraryDialog(DesktopLibraryDialog.DeleteAlbum(album)) }
            }
        }
    }
}

@Composable
private fun EditCustomAlbumDialog(
    album: DesktopCustomAlbum?,
    index: DesktopMediaIndex,
    onDismiss: () -> Unit,
    onSave: suspend (String, List<CatalogId>) -> Boolean,
) {
    val palette = desktopPalette()
    val scope = rememberCoroutineScope()
    val options = remember(index.folders, index.tracks, index.downloads, album) {
        val folders = index.folderAlbumTracks()
        val previous = album?.songs.orEmpty().toSet()
        val existing = if (previous.isEmpty()) emptyMap() else index.customAlbumTracks().filterKeys { it in previous }
        (folders + existing).entries.toList()
    }
    var title by remember { mutableStateOf(album?.title.orEmpty()) }
    var query by remember { mutableStateOf("") }
    var selected by remember { mutableStateOf(album?.songs.orEmpty().toSet()) }
    var saving by remember { mutableStateOf(false) }
    var failed by remember { mutableStateOf(false) }
    val matches = remember(options, query) {
        val terms = query.trim().split(Regex("\\s+")).filter(String::isNotEmpty)
        options.filter { it.value.matchesAlbumSearch(terms) }
    }
    Dialog(onDismissRequest = { if (!saving) onDismiss() }) {
        Column(
            Modifier.width(460.dp).heightIn(max = 550.dp).background(palette.surface, RoundedCornerShape(18.dp)).padding(24.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Text(if (album == null) "New album" else "Edit album", fontSize = 21.sp, fontWeight = FontWeight.Bold)
            NucleusTextField(title, { title = it }, singleLine = true, enabled = !saving, modifier = Modifier.fillMaxWidth(),
                placeholder = { Text("Album name") })
            SearchField(query, { query = it }, Modifier.fillMaxWidth(), compact = true,
                placeholder = "Search by song, artist, or album", label = "Search tracks for this album")
            Text(when {
                options.isEmpty() -> "Add and scan a music folder in Local Music first."
                matches.isEmpty() -> "No tracks match this search."
                else -> "${selected.size} selected"
            }, color = palette.muted, fontSize = 13.sp)
            LazyColumn(Modifier.weight(1f, fill = false)) {
                itemsIndexed(matches, key = { _, item -> item.key }) { _, (id, track) ->
                    val checked = id in selected
                    Row(
                        Modifier.fillMaxWidth().toggleable(checked, enabled = !saving, role = Role.Checkbox) {
                            selected = if (it) selected + id else selected - id
                        }.heightIn(min = 42.dp).padding(vertical = 6.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        DesktopGlyph(if (checked) DesktopGlyphKind.SAVED else DesktopGlyphKind.MAXIMIZE, palette.muted, 16.dp)
                        Column {
                            Text(track.title, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            Text(listOfNotNull(track.artists.joinToString().takeIf(String::isNotBlank), track.albumMetadata()?.title).joinToString(" · "),
                                color = palette.muted, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        }
                    }
                }
            }
            if (failed) Text("Couldn't save the album. Check that the selected files are available in Local Music.", color = palette.muted, fontSize = 13.sp)
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                MediaButton("Cancel", enabled = !saving, onClick = onDismiss)
                MediaButton("Save", enabled = title.isNotBlank() && selected.isNotEmpty() && !saving, filled = true) {
                    if (!saving) {
                        saving = true
                        failed = false
                        scope.launch {
                            try {
                                if (onSave(title, selected.toList())) onDismiss() else failed = true
                            } catch (cancelled: CancellationException) {
                                throw cancelled
                            } catch (_: Exception) {
                                failed = true
                            } finally {
                                saving = false
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun EmptyMusicLibrary(media: DesktopMediaLibrary) {
    Column(Modifier.padding(top = 24.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        Text("Bring your music with you.", fontSize = 23.sp, fontWeight = FontWeight.Bold)
        Text("Add a music folder or download songs for offline listening.", color = DesktopMuted, fontSize = 15.sp)
        MediaButton("Add music folder", filled = true) { chooseMediaFolder(media::addFolder) }
    }
}

@Composable
private fun LocalSongRow(song: DesktopLocalSong, index: Int, now: DesktopLocalNow, onPlay: () -> Unit, onFavorite: () -> Unit, onPlaylist: () -> Unit,
    onRemove: (() -> Unit)?, onMoveUp: (() -> Unit)?, onMoveDown: (() -> Unit)?) {
    val palette = desktopPalette()
    val track = song.track
    val selected = track.catalogId() == now.id
    val player: DesktopMusicController = koinInject()
    var menu by remember(song.libraryId) { mutableStateOf(false) }
    Box {
    Row(Modifier.fillMaxWidth().height(54.dp).drawBehind { drawLine(palette.separator, Offset(0f, size.height), Offset(size.width, size.height), .5.dp.toPx()) }.clip(RoundedCornerShape(6.dp)).background(if (selected) palette.foreground.copy(alpha = 0.06f) else Color.Transparent)
        .desktopInteractive(scale = 1f, hoverColor = palette.foreground.copy(alpha = .03f), onContextMenu = { menu = true }, onClick = onPlay).padding(horizontal = 6.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Text((index + 1).toString(), color = palette.muted, fontSize = 12.sp, modifier = Modifier.width(25.dp))
         LocalCover(track.artworkUrl, Modifier.size(40.dp))
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            Text(track.title, color = if (selected) palette.accent else palette.foreground, fontSize = 13.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(track.artists.joinToString().ifBlank { "Unknown Artist" }, color = palette.muted, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
         }
         song.playedAt?.let { Text(historyTimestamp(it), color = palette.muted, fontSize = 12.sp) }
         Text(track.durationMs?.let { "${it / 60000}:${((it / 1000) % 60).toString().padStart(2, '0')}" } ?: "—", color = palette.muted, fontSize = 12.sp, modifier = Modifier.width(40.dp))
         PlayerGlyphButton(if (song.favorite) DesktopGlyphKind.FAVORITED else DesktopGlyphKind.FAVORITE,
             if (song.favorite) "Remove ${track.title} from favourites" else "Favourite ${track.title}",
             song.favorite, 30, 16, onClick = onFavorite)
        PlayerGlyphButton(DesktopGlyphKind.ADD_TO_PLAYLIST, "Add to playlist", size = 30, icon = 17, onClick = onPlaylist)
        PlayerGlyphButton(DesktopGlyphKind.MORE, "Options for ${track.title}", size = 28, icon = 16, onClick = { menu = true })
        if (onRemove != null) {
            PlayerGlyphButton(DesktopGlyphKind.MOVE_UP, "Move up", size = 28, icon = 16, enabled = onMoveUp != null, onClick = onMoveUp ?: {})
            PlayerGlyphButton(DesktopGlyphKind.MOVE_DOWN, "Move down", size = 28, icon = 16, enabled = onMoveDown != null, onClick = onMoveDown ?: {})
            PlayerGlyphButton(DesktopGlyphKind.REMOVE, "Remove from playlist", size = 28, icon = 16, onClick = onRemove)
        }
    }
    dev.nucleusframework.macoscompose.components.DropdownMenu(menu, { menu = false }) {
        dev.nucleusframework.macoscompose.components.DropdownMenuItem(onClick = { menu = false; onPlay() }) { Text("Play") }
         dev.nucleusframework.macoscompose.components.DropdownMenuItem(onClick = { menu = false; player.appendQueue(listOf(track)) }) { Text("Add to Queue") }
         dev.nucleusframework.macoscompose.components.DropdownMenuItem(onClick = { menu = false; onFavorite() }) { Text(if (song.favorite) "Remove from Favourites" else "Add to Favourites") }
        dev.nucleusframework.macoscompose.components.DropdownMenuItem(onClick = { menu = false; onPlaylist() }) { Text("Add to Playlist…") }
        if (onRemove != null) dev.nucleusframework.macoscompose.components.DropdownMenuItem(onClick = { menu = false; onRemove() }) { Text("Remove from Playlist") }
    }
    }
}

@Composable
private fun LocalArtworkCard(
    title: String, subtitle: String, artwork: String?, circle: Boolean = false,
    favorite: Boolean = false, onFavorite: (() -> Unit)? = null, playlistId: String? = null,
    modifier: Modifier = Modifier.width(212.dp), onContextMenu: (() -> Unit)? = null, onClick: () -> Unit,
) {
    Column(modifier.desktopInteractive(scale = .985f, onContextMenu = onContextMenu, onClick = onClick), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Box {
            val coverSize = Modifier.fillMaxWidth().aspectRatio(1f)
            if (playlistId != null) DesktopLocalPlaylistCover(playlistId, coverSize, artwork)
            else LocalCover(artwork, coverSize, circle)
            if (onFavorite != null) {
                val palette = desktopPalette()
                Box(Modifier.align(Alignment.TopEnd).padding(8.dp).background(palette.surface, CircleShape)) {
                    PlayerGlyphButton(if (favorite) DesktopGlyphKind.FAVORITED else DesktopGlyphKind.FAVORITE,
                        if (favorite) "Remove $title from favourites" else "Favourite $title",
                        selected = favorite, size = 36, icon = 18, onClick = onFavorite)
                }
            }
        }
        Text(title, fontSize = 13.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
        Text(subtitle, color = DesktopMuted, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

@Composable
internal fun LocalCover(path: String?, modifier: Modifier, circle: Boolean = false) {
    val palette = desktopPalette()
    Box(modifier.clip(if (circle) CircleShape else RoundedCornerShape(12.dp)).background(palette.surface), contentAlignment = Alignment.Center) {
        DesktopGlyph(DesktopGlyphKind.MUSIC_NOTE, palette.muted.copy(alpha = 0.35f), 24.dp)
        RemoteArtwork(path?.let(::desktopArtworkUri), Modifier.fillMaxSize())
    }
}

internal fun desktopArtworkUri(path: String) =
    if (path.startsWith("http:") || path.startsWith("https:") || path.startsWith("file:")) path else File(path).toURI().toString()

@Composable
private fun DownloadRow(download: DesktopDownload, onPause: () -> Unit, onResume: () -> Unit, onDelete: () -> Unit, onPlay: () -> Unit) {
    val palette = desktopPalette()
    val progress by androidx.compose.animation.core.animateFloatAsState(
        (download.receivedBytes.toFloat() / (download.totalBytes ?: Long.MAX_VALUE).coerceAtLeast(1)).coerceIn(0f, 1f),
        androidx.compose.animation.core.tween(if (LocalDesktopReducedMotion.current) 0 else 240), label = "Download progress")
    Column(Modifier.fillMaxWidth().padding(vertical = 8.dp).background(palette.surface, RoundedCornerShape(10.dp)).padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            LocalCover(download.track.artworkUrl, Modifier.size(48.dp))
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text(download.track.title, fontSize = 14.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(download.message ?: "${download.status.name.lowercase().replaceFirstChar { it.titlecase() }} · ${download.receivedBytes / (1024 * 1024)} MB" +
                    (download.totalBytes?.let { " / ${it / (1024 * 1024)} MB" } ?: ""), color = palette.muted, fontSize = 12.sp)
            }
            when (download.status) {
                DesktopDownloadStatus.COMPLETE -> MediaButton("Play", onClick = onPlay)
                DesktopDownloadStatus.DOWNLOADING, DesktopDownloadStatus.QUEUED -> MediaButton("Pause", onClick = onPause)
                else -> MediaButton("Resume", onClick = onResume)
            }
            MediaButton("Delete", onClick = onDelete)
        }
        if (download.status != DesktopDownloadStatus.COMPLETE) Box(Modifier.fillMaxWidth().height(3.dp).background(palette.foreground.copy(alpha = 0.08f), CircleShape)) {
            Box(Modifier.fillMaxWidth(progress)
                .fillMaxHeight().background(palette.accent, CircleShape))
        }
    }
}

@Composable
internal fun MediaButton(label: String, enabled: Boolean = true, filled: Boolean = false, onClick: () -> Unit) {
    PushButton(
        text = label.replace("?  ", ""), onClick = onClick, enabled = enabled,
        style = if (filled) PushButtonStyle.Default
            else PushButtonStyle.Neutral,
    )
}

@Composable
internal fun MediaTextDialog(title: String, initial: String, onDismiss: () -> Unit, onSave: (String) -> Unit) {
    var value by remember(initial) { mutableStateOf(initial) }
    NucleusDialog(
        visible = true, onDismissRequest = onDismiss, title = title, confirmText = "Save",
        onConfirm = { if (value.isNotBlank()) onSave(value.trim()) },
    ) {
        NucleusTextField(value, { value = it }, singleLine = true,
            modifier = Modifier.fillMaxWidth(), placeholder = { Text("Playlist name") })
    }
}

@Composable
internal fun LocalPlaylistPicker(
    playlists: List<PlaylistSummary>,
    selectionTitle: String,
    onDismiss: () -> Unit,
    onSelect: suspend (String) -> Boolean,
    onCreate: suspend (String) -> Boolean,
) {
    val palette = desktopPalette()
    val scope = rememberCoroutineScope()
    var name by remember { mutableStateOf("") }
    var saving by remember { mutableStateOf(false) }
    var failed by remember { mutableStateOf(false) }
    val editablePlaylists = remember(playlists) { playlists.filter { it.isLocal && it.isEditable } }
    fun save(operation: suspend () -> Boolean) {
        if (saving) return
        saving = true
        failed = false
        scope.launch {
            try {
                if (operation()) onDismiss() else failed = true
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (_: Exception) {
                failed = true
            } finally {
                saving = false
            }
        }
    }
    Dialog(onDismissRequest = { if (!saving) onDismiss() }) {
        Column(Modifier.width(400.dp).heightIn(max = 500.dp).background(palette.surface, RoundedCornerShape(18.dp)).padding(24.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
            Text("Add to playlist", fontSize = 21.sp, fontWeight = FontWeight.Bold)
            Text(selectionTitle, color = palette.muted, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
            NucleusTextField(name, { name = it }, singleLine = true, enabled = !saving, modifier = Modifier.fillMaxWidth(),
                placeholder = { Text("New playlist name") })
            MediaButton("Create and add", enabled = name.isNotBlank() && !saving, filled = true) {
                val title = name.trim()
                save { onCreate(title) }
            }
            if (editablePlaylists.isNotEmpty()) LazyColumn(Modifier.weight(1f, fill = false)) {
                itemsIndexed(editablePlaylists, key = { _, item -> item.id }) { _, item ->
                    Text(item.name, Modifier.fillMaxWidth().clickable(enabled = !saving, role = Role.Button) {
                        save { onSelect(item.id) }
                    }.padding(vertical = 12.dp), fontSize = 15.sp)
                }
            }
            if (failed) Text("Couldn't add to the playlist. Try again.", color = palette.muted, fontSize = 13.sp)
            MediaButton("Cancel", enabled = !saving, onClick = onDismiss)
        }
    }
}

@Composable
private fun MediaConfirmDialog(title: String, message: String, onDismiss: () -> Unit, onConfirm: () -> Unit) {
    NucleusDialog(
        visible = true, onDismissRequest = onDismiss, title = title, confirmText = "Cancel", onConfirm = onDismiss,
        cancelText = null, destructiveText = "Delete", onDestructive = onConfirm,
    ) { Text(message, fontSize = 14.sp) }
}

internal fun chooseMediaFolder(onSelected: (File) -> Unit) {
    EventQueue.invokeLater {
        showMediaFolderDialog("Choose music folder")?.let(onSelected)
    }
}

internal fun showMediaFolderDialog(title: String, initialDirectory: File? = null): File? {
    val chooser = object : JFileChooser(initialDirectory) {
        override fun createDialog(parent: java.awt.Component?): javax.swing.JDialog = super.createDialog(parent).apply {
            // The Tao window has no AWT owner; keep the picker in front of it.
            if (parent == null) { isAlwaysOnTop = true; setLocationRelativeTo(null) }
        }
    }.apply {
        fileSelectionMode = JFileChooser.DIRECTORIES_ONLY
        dialogTitle = title
    }
    val owner = KeyboardFocusManager.getCurrentKeyboardFocusManager().activeWindow
    val result = chooser.showOpenDialog(owner)
    return chooser.selectedFile.takeIf { result == JFileChooser.APPROVE_OPTION }
}
