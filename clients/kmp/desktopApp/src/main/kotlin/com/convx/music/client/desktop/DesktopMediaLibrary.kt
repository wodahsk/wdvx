package com.convx.music.client.desktop

import com.convx.music.catalog.*
import com.convx.music.library.*
import com.convx.music.playback.PlaybackAlbum
import com.convx.music.playback.PlaybackRequestTrack
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import org.bytedeco.javacv.FFmpegFrameGrabber
import java.io.File
import java.nio.file.*
import java.nio.file.attribute.BasicFileAttributes
import java.security.MessageDigest
import java.time.Instant
import java.time.ZoneId
import java.util.UUID

internal const val LOCAL_MUSIC_PROVIDER = "local"

@Serializable
internal data class DesktopLibraryTrack(
    val id: String,
    val filePath: String,
    val title: String,
    val artists: List<String> = emptyList(),
    val album: String? = null,
    val durationMs: Long? = null,
    val artworkPath: String? = null,
    val modifiedAt: Long = 0,
    val bytes: Long = 0,
    val addedAt: Long = System.currentTimeMillis(),
    val favorite: Boolean = false,
    val playCount: Int = 0,
    val lastPlayedAt: Long? = null,
    val downloadedFrom: PlaybackRequestTrack? = null,
    val lyricsText: String? = null,
    val albumArtist: String? = null,
    val listenedMillis: Long = 0L,
    val catalogAlbumChecked: Boolean = false,
    val discNumber: Int? = null,
    val trackNumber: Int? = null,
    val catalogAlbumPosition: Int? = null,
    val albumOrderTagsChecked: Boolean = false,
    val catalogAlbumOrderChecked: Boolean = false,
) {
    fun albumMetadata(): PlaybackAlbum? = downloadedFrom?.album?.takeIf { it.title.isNotBlank() }
        ?: album?.trim()?.takeIf(String::isNotEmpty)?.let { PlaybackAlbum(it) }

    fun request() = downloadedFrom?.copy(album = albumMetadata()) ?: PlaybackRequestTrack(
        LOCAL_MUSIC_PROVIDER, id, title, artists, durationMs, artworkPath?.let { File(it).toURI().toString() },
        album = albumMetadata(),
    )
    fun playbackCatalogId() = downloadedFrom?.catalogId() ?: CatalogId(LOCAL_MUSIC_PROVIDER, id)

    fun withLibraryState(previous: DesktopLibraryTrack): DesktopLibraryTrack {
        val release = downloadedFrom?.let { it.album ?: previous.downloadedFrom?.album }
        return copy(
            favorite = previous.favorite, playCount = previous.playCount, lastPlayedAt = previous.lastPlayedAt,
            addedAt = previous.addedAt, listenedMillis = previous.listenedMillis,
            album = album ?: release?.title, downloadedFrom = downloadedFrom?.copy(album = release),
            catalogAlbumChecked = catalogAlbumChecked || previous.catalogAlbumChecked,
            catalogAlbumPosition = catalogAlbumPosition ?: previous.catalogAlbumPosition,
            catalogAlbumOrderChecked = catalogAlbumOrderChecked || previous.catalogAlbumOrderChecked,
        )
    }

    fun catalogEntry() = CatalogEntry.Track(CatalogId(LOCAL_MUSIC_PROVIDER, id), title,
        listOfNotNull(artworkPath?.let { File(it).toURI().toString() }), artists.map { CatalogArtist(null, it) },
        albumMetadata()?.let { CatalogAlbumReference(null, it.title) }, durationMs, false, false, true, favorite)
}

@Serializable
internal enum class DesktopDownloadStatus { QUEUED, DOWNLOADING, PAUSED, COMPLETE, FAILED }

@Serializable
internal data class DesktopDownload(
    val track: PlaybackRequestTrack,
    val fileName: String,
    val status: DesktopDownloadStatus = DesktopDownloadStatus.QUEUED,
    val receivedBytes: Long = 0,
    val totalBytes: Long? = null,
    val mimeType: String? = null,
    val message: String? = null,
    val directory: String? = null,
    val bitrate: Int = 0,
)

@Serializable
internal data class DesktopCustomAlbum(val id: String, val title: String, val songs: List<CatalogId>)

@Serializable
internal data class DesktopRecentPlay(val track: PlaybackRequestTrack, val playedAt: Long)

@Serializable
internal data class DesktopMediaIndex(
    val folders: List<String> = emptyList(),
    val tracks: List<DesktopLibraryTrack> = emptyList(),
    val downloads: List<DesktopDownload> = emptyList(),
    val downloadDirectory: String? = null,
    val files: List<String> = emptyList(),
    val favoriteTracks: List<CatalogEntry.Track> = emptyList(),
    val favoriteAlbums: List<CatalogEntry.Album> = emptyList(),
    val favoriteLocalAlbumKeys: Set<String> = emptySet(),
    @SerialName("downloadAlbums") val customAlbums: List<DesktopCustomAlbum> = emptyList(),
    val recentPlays: List<DesktopRecentPlay> = emptyList(),
    val favoriteArtistKeys: Set<String> = emptySet(),
    val playlistCovers: Map<String, String> = emptyMap(),
    val listeningDays: Map<String, List<DesktopDailyListening>> = emptyMap(),
) {
    fun folderAlbumTracks(): Map<CatalogId, DesktopLibraryTrack> {
        if (folders.isEmpty()) return emptyMap()
        val roots = folders.map { Path.of(it).normalize() }
        return tracks.asSequence().filter { track ->
            val path = Path.of(track.filePath).normalize()
            roots.any(path::startsWith)
        }.associateBy(DesktopLibraryTrack::playbackCatalogId)
    }

    fun customAlbumTracks() = completedDownloadTracks() + folderAlbumTracks()

    private fun completedDownloadTracks(): Map<CatalogId, DesktopLibraryTrack> {
        val completed = downloads.asSequence().filter { it.status == DesktopDownloadStatus.COMPLETE }
            .map { it.track.catalogId() }.toSet()
        return tracks.mapNotNull { track ->
            val id = track.downloadedFrom?.catalogId() ?: return@mapNotNull null
            if (id in completed) id to track else null
        }.toMap()
    }

    fun favoriteCatalogIds(): Set<CatalogId> = buildSet {
        favoriteTracks.forEach { add(it.id) }
        tracks.forEach { if (it.favorite) it.downloadedFrom?.let { download -> add(download.catalogId()) } }
    }

    fun withFavoriteTrack(track: CatalogEntry.Track, favorite: Boolean): DesktopMediaIndex {
        val remaining = favoriteTracks.filterNot { it.id == track.id }
        return copy(
            favoriteTracks = if (favorite) listOf(track.copy(isInLibrary = true)) + remaining else remaining,
            tracks = tracks.map {
                if (it.downloadedFrom?.catalogId() == track.id) it.copy(favorite = favorite) else it
            },
        )
    }
}

internal data class DesktopMediaLibraryState(
    val index: DesktopMediaIndex = DesktopMediaIndex(),
    val scanning: Boolean = false,
    val scannedFiles: Int = 0,
    val totalFiles: Int = 0,
    val message: String? = null,
)

/** Filesystem adapter; folder removal only updates the index, never the user's media files. */
internal class DesktopMediaLibrary(
    private val indexFile: File,
    private val artworkDirectory: File,
    private val writer: MusicLibraryWriter,
) {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val mutex = Mutex()
    private val ready = CompletableDeferred<Unit>()
    private val json = Json { ignoreUnknownKeys = true; encodeDefaults = true; prettyPrint = true }
    private val mutableState = MutableStateFlow(DesktopMediaLibraryState())
    val state = mutableState.asStateFlow()
    private var scanning: Job? = null
    private val scanGeneration = java.util.concurrent.atomic.AtomicInteger()

    init {
        scope.launch {
            val index = readIndex(indexFile) ?: readIndex(File(indexFile.path + ".bak")) ?: DesktopMediaIndex()
            val loaded = index.copy(downloads = index.downloads.map {
                if (it.status in listOf(DesktopDownloadStatus.DOWNLOADING, DesktopDownloadStatus.QUEUED)) it.copy(status = DesktopDownloadStatus.PAUSED) else it
            })
            mutableState.update { it.copy(index = loaded) }
            ready.complete(Unit)
        }
    }

    private fun readIndex(file: File): DesktopMediaIndex? = try {
        if (file.isFile) json.decodeFromString<DesktopMediaIndex>(file.readText()) else null
    } catch (_: Exception) { null }

    suspend fun awaitReady() = ready.await()
    fun report(message: String) { mutableState.update { it.copy(message = message) } }

    fun playlistCoverFile(name: String?): File? = name?.takeIf(playlistImageName::matches)
        ?.let(artworkDirectory::resolve)?.takeIf(File::isFile)

    fun setPlaylistCover(id: CatalogId, source: File?) = scope.launch {
        var pending: File? = null
        var previous: String? = null
        try {
            if (source != null) {
                val image = readDesktopImage(source)
                artworkDirectory.mkdirs()
                pending = File(artworkDirectory, "playlist-${UUID.randomUUID()}.png")
                pending.writeBytes(image)
            }
            val key = id.playlistCoverKey()
            updateIndex { index ->
                previous = index.playlistCovers[key]
                val covers = index.playlistCovers - key
                if (previous == null && pending == null) index
                else index.copy(playlistCovers = pending?.let { covers + (key to it.name) } ?: covers)
            }
        } catch (cancelled: CancellationException) {
            pending?.delete()
            throw cancelled
        } catch (error: Exception) {
            pending?.delete()
            report(if (error is IllegalArgumentException) error.message ?: "Couldn't read this cover." else "Couldn't save the playlist cover.")
            return@launch
        }
        playlistCoverFile(previous)?.delete()
    }

    suspend fun cacheArtwork(url: String?): String? = withContext(Dispatchers.IO) {
        if (url.isNullOrBlank() || !url.startsWith("https://")) return@withContext null
        val digest = MessageDigest.getInstance("SHA-256").digest(url.toByteArray()).joinToString("") { "%02x".format(it) }
        val destination = File(artworkDirectory, "download-$digest.jpg")
        if (destination.isFile) return@withContext destination.path
        for (candidate in com.convx.music.designsystem.artworkUrlCandidates(url, 768)) {
            ensureActive()
            val connection = try { java.net.URI(candidate).toURL().openConnection() as java.net.HttpURLConnection } catch (_: Exception) { continue }
            try {
                connection.connectTimeout = 5_000
                connection.readTimeout = 5_000
                if (connection.responseCode != 200 || !connection.contentType.orEmpty().startsWith("image/")) continue
                val bytes = connection.inputStream.use { it.readNBytes(4 * 1024 * 1024 + 1) }
                if (bytes.isEmpty() || bytes.size > 4 * 1024 * 1024) continue
                artworkDirectory.mkdirs()
                destination.writeBytes(bytes)
                return@withContext destination.path
            } catch (cancelled: CancellationException) { throw cancelled }
            catch (_: Exception) { }
            finally { connection.disconnect() }
        }
        null
    }

    suspend fun cacheTracks(tracks: List<DesktopLibraryTrack>) {
        writer.saveTracks(tracks.map { track -> PlaylistSyncTrack(track.id, track.title,
            track.artists.map { PlaylistSyncArtist(null, it) }, track.durationMs?.div(1_000)?.toInt(),
            track.artworkPath?.let { File(it).toURI().toString() }, track.albumMetadata()?.let { album ->
                PlaylistSyncAlbum(album.id ?: "local:${album.title.lowercase()}", album.title)
            },
            null, null, false, null, null, false) })
    }

    suspend fun readMissingAlbumTags() = withContext(Dispatchers.IO) {
        ready.await()
        val tagged = state.value.index.tracks.mapNotNull { track ->
            if (track.albumOrderTagsChecked || (track.albumMetadata() == null && track.downloadedFrom == null)) return@mapNotNull null
            val file = File(track.filePath)
            if (!file.isFile || !file.canRead()) return@mapNotNull null
            ensureActive()
            track.id to (track.downloadedFrom?.let { readDownloadedTrack(file, it) } ?: readTrack(file))
        }.toMap()
        if (tagged.isEmpty()) return@withContext
        updateIndex { index ->
            index.copy(tracks = index.tracks.map { track ->
                val read = tagged[track.id]
                if (read == null || track.albumOrderTagsChecked) track
                else track.copy(
                    album = track.album ?: read.album, albumArtist = track.albumArtist ?: read.albumArtist,
                    artworkPath = track.artworkPath ?: read.artworkPath,
                    downloadedFrom = track.downloadedFrom?.copy(album = track.albumMetadata() ?: read.albumMetadata()),
                    discNumber = read.discNumber, trackNumber = read.trackNumber, albumOrderTagsChecked = true,
                )
            })
        }
    }

    suspend fun updateAlbumOrder(album: CatalogId, positions: Map<CatalogId, Int>) = withContext(Dispatchers.IO) {
        updateIndex { index ->
            val tracks = index.tracks.map { track ->
                if (track.catalogAlbumId() != album) track
                else track.copy(
                    catalogAlbumPosition = positions[track.playbackCatalogId()] ?: track.catalogAlbumPosition,
                    catalogAlbumOrderChecked = true,
                )
            }
            if (tracks == index.tracks) index else index.copy(tracks = tracks)
        }
    }

    suspend fun updateDownloadAlbums(checkedIds: Set<String>, albums: Map<String, PlaybackAlbum>) = withContext(Dispatchers.IO) {
        updateIndex { index ->
            val tracks = index.tracks.map { track ->
                val request = track.downloadedFrom
                if (request?.providerId != YOUTUBE_MUSIC_PROVIDER || request.id !in checkedIds || track.albumMetadata() != null) track
                else {
                    val album = albums[request.id]
                    track.copy(album = album?.title, downloadedFrom = request.copy(album = album), catalogAlbumChecked = true)
                }
            }
            if (tracks == index.tracks) index else index.copy(tracks = tracks)
        }
    }

    suspend fun updateIndex(transform: (DesktopMediaIndex) -> DesktopMediaIndex) {
        ready.await()
        mutex.withLock {
            val current = mutableState.value.index
            val next = transform(current)
            if (next === current) return@withLock
            indexFile.parentFile.mkdirs()
            val temporary = File(indexFile.path + ".tmp")
            temporary.writeText(json.encodeToString(next))
            if (indexFile.isFile) Files.copy(indexFile.toPath(), File(indexFile.path + ".bak").toPath(), StandardCopyOption.REPLACE_EXISTING)
            try {
                Files.move(temporary.toPath(), indexFile.toPath(), StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING)
            } catch (_: AtomicMoveNotSupportedException) {
                Files.move(temporary.toPath(), indexFile.toPath(), StandardCopyOption.REPLACE_EXISTING)
            }
            mutableState.update { it.copy(index = next) }
        }
    }

    suspend fun saveCustomAlbum(id: String?, title: String, songs: List<CatalogId>): String? = withContext(Dispatchers.IO) {
        if (title.isBlank() || songs.isEmpty()) return@withContext null
        val album = DesktopCustomAlbum(id ?: UUID.randomUUID().toString(), title.trim(), songs.distinct())
        var saved = false
        updateIndex { index ->
            val previous = index.customAlbums.firstOrNull { it.id == id }
            if (id != null && previous == null) return@updateIndex index
            val available = index.folderAlbumTracks()
            val existingSongs = previous?.songs.orEmpty().toSet()
            val additionsAvailable = album.songs.filterNot { it in existingSongs }.all { song ->
                val path = available[song]?.filePath ?: return@all false
                val file = File(path)
                file.isFile && file.canRead()
            }
            if (!additionsAvailable) return@updateIndex index

            saved = true
            index.copy(customAlbums = if (previous == null) index.customAlbums + album else {
                index.customAlbums.map { if (it.id == id) album else it }
            })
        }
        album.id.takeIf { saved }
    }

    suspend fun deleteCustomAlbum(id: String) = withContext(Dispatchers.IO) {
        updateIndex { index -> index.copy(
            customAlbums = index.customAlbums.filterNot { it.id == id },
            favoriteLocalAlbumKeys = index.favoriteLocalAlbumKeys - customAlbumKey(id),
        ) }
    }

    fun addFolder(folder: File) = scope.launch {
        try {
            val path = folder.canonicalFile
            if (!path.isDirectory || !path.canRead()) {
                report("This folder is unavailable. Choose a readable music folder.")
                return@launch
            }
            updateIndex { it.copy(folders = (it.folders + path.path).distinct()) }
            rescan()
        } catch (cancelled: CancellationException) { throw cancelled }
        catch (_: Exception) { report("Couldn't save your music folder. Check the app's storage and try again.") }
    }

    suspend fun importFiles(files: List<File>): List<DesktopLibraryTrack> = withContext(Dispatchers.IO) {
        ready.await()
        val imported = files.asSequence().take(256).map { it.canonicalFile }
            .filter { it.isFile && it.canRead() && it.extension.lowercase() in AUDIO_EXTENSIONS }
            .distinctBy { it.path }.map { file -> ensureActive(); readTrack(file) }.toList()
        if (imported.isEmpty()) return@withContext emptyList()
        updateIndex { current ->
            val previous = current.tracks.associateBy { it.id }
            current.copy(files = (current.files + imported.map { it.filePath }).distinct(),
                tracks = (current.tracks + imported.map { track -> previous[track.id] ?: track }).distinctBy { it.id })
        }
        cacheTracks(imported)
        imported
    }

    fun removeFolder(folder: String) = scope.launch {
        try {
            updateIndex { it.copy(folders = it.folders - folder) }
            rescan()
        } catch (cancelled: CancellationException) { throw cancelled }
        catch (_: Exception) { report("Couldn't remove this folder from your library. Try again.") }
    }

    fun setFavorite(id: String, favorite: Boolean) = updateFavorites { index ->
        val file = index.tracks.firstOrNull { it.id == id }
        val download = file?.downloadedFrom
        if (download == null) {
            index.copy(tracks = index.tracks.map { if (it.id == id) it.copy(favorite = favorite) else it })
        } else {
            val catalog = index.favoriteTracks.firstOrNull { it.id == download.catalogId() } ?: download.catalogTrack(file.albumMetadata()?.title)
            index.withFavoriteTrack(catalog, favorite)
        }
    }

    fun setFavoriteTrack(track: CatalogEntry.Track, favorite: Boolean) = updateFavorites { index ->
        index.withFavoriteTrack(track, favorite)
    }

    fun setFavoriteAlbum(album: CatalogEntry.Album, favorite: Boolean) = updateFavorites { index ->
        val remaining = index.favoriteAlbums.filterNot { it.id == album.id }
        index.copy(favoriteAlbums = if (favorite) listOf(album) + remaining else remaining)
    }

    fun setFavoriteLocalAlbum(key: String, favorite: Boolean) = updateFavorites { index ->
        val previous = index.tracks.filter { it.albumGroupKey() == key }.mapNotNull(DesktopLibraryTrack::legacyAlbumKey)
        val remaining = index.favoriteLocalAlbumKeys - previous.toSet() - key
        index.copy(favoriteLocalAlbumKeys = if (favorite) remaining + key else remaining)
    }

    fun setFavoriteArtist(name: String, favorite: Boolean) = updateFavorites { index ->
        val key = artistKey(name)
        index.copy(favoriteArtistKeys = if (favorite) index.favoriteArtistKeys + key else index.favoriteArtistKeys - key)
    }

    private fun updateFavorites(transform: (DesktopMediaIndex) -> DesktopMediaIndex) = scope.launch {
        try {
            updateIndex(transform)
        } catch (cancelled: CancellationException) { throw cancelled }
        catch (_: Exception) { report("Couldn't update your favourites. Try again.") }
    }

    fun recordPlayed(track: PlaybackRequestTrack, playedAt: Long = System.currentTimeMillis()) = scope.launch {
        val id = track.catalogId()
        try {
            updateIndex { index ->
                val previous = index.recentPlays.filterNot { it.track.catalogId() == id }
                var local = false
                val updated = index.copy(
                    tracks = index.tracks.map { item ->
                        if (item.playbackCatalogId() != id || !File(item.filePath).isFile) item else {
                            local = true
                            item.copy(playCount = item.playCount + 1, lastPlayedAt = playedAt)
                        }
                    },
                    // shortcut: keep 500 recent tracks in the index, move history to a database for longer retention.
                    recentPlays = (listOf(DesktopRecentPlay(track, playedAt)) + previous).take(500),
                )
                if (local) updated.addDailyListening(Instant.ofEpochMilli(playedAt).atZone(ZoneId.systemDefault()).toLocalDate(), id, plays = 1)
                else updated
            }
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            report("Couldn't save your listening history.")
        }
    }

    suspend fun recordListeningTime(id: CatalogId, millis: Long, endedAt: Long = System.currentTimeMillis()) = withContext(Dispatchers.IO) {
        try {
            updateIndex { index ->
                val tracks = index.tracks.map { track ->
                    if (track.playbackCatalogId() == id && File(track.filePath).isFile)
                        track.copy(listenedMillis = track.listenedMillis + millis)
                    else track
                }
                if (tracks == index.tracks) index
                else index.copy(tracks = tracks).addListeningInterval(id, millis, endedAt, ZoneId.systemDefault())
            }
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            report("Couldn't save your listening time.")
        }
    }

    fun downloadedFile(track: PlaybackRequestTrack): File? = mutableState.value.index.tracks.firstOrNull {
        it.downloadedFrom?.id == track.id && it.downloadedFrom.providerId == track.providerId
    }?.filePath?.let(::File)?.takeIf { it.isFile }

    @Synchronized
    fun rescan() {
        scanning?.cancel()
        val generation = scanGeneration.incrementAndGet()
        scanning = scope.launch {
            ready.await()
            mutableState.update { it.copy(scanning = true, scannedFiles = 0, totalFiles = 0, message = null) }
            try {
                val initial = mutableState.value.index
                val files = initial.files.map(::File).filter { it.isFile && it.canRead() }.toMutableList()
                val unavailable = mutableListOf<Path>()
                initial.folders.forEach { root ->
                    val path = Path.of(root)
                    if (!Files.isDirectory(path) || !Files.isReadable(path)) { unavailable.add(path); return@forEach }
                    Files.walkFileTree(path, object : SimpleFileVisitor<Path>() {
                        override fun visitFile(file: Path, attributes: BasicFileAttributes): FileVisitResult {
                            ensureActive()
                            if (attributes.isRegularFile && file.fileName.toString().substringAfterLast('.').lowercase() in AUDIO_EXTENSIONS) files.add(file.toFile())
                            return FileVisitResult.CONTINUE
                        }
                        override fun visitFileFailed(file: Path, error: java.io.IOException) = FileVisitResult.CONTINUE
                    })
                }
                val uniqueFiles = files.distinctBy { it.canonicalPath }
                mutableState.update { it.copy(totalFiles = uniqueFiles.size) }
                val existing = initial.tracks.associateBy { it.filePath }
                val scanned = ArrayList<DesktopLibraryTrack>(uniqueFiles.size)
                var lastPublish = System.currentTimeMillis()
                uniqueFiles.forEachIndexed { index, file ->
                    ensureActive()
                    val old = existing[file.path]
                    val result = when {
                        old != null && old.albumOrderTagsChecked && old.modifiedAt == file.lastModified() && old.bytes == file.length() -> old
                        old?.downloadedFrom != null -> readDownloadedTrack(file, old.downloadedFrom)
                        else -> readTrack(file)
                    }
                    scanned.add(result)
                    mutableState.update { it.copy(scannedFiles = index + 1) }
                    if (index == 0 || (index + 1) % 20 == 0 || System.currentTimeMillis() - lastPublish >= 1_000) {
                        val batch = scanned.toList()
                        updateIndex { current ->
                            val byId = current.tracks.associateBy { it.id }
                            current.copy(tracks = (current.tracks + batch.map { track ->
                                byId[track.id]?.let(track::withLibraryState) ?: track
                            }).associateBy { it.id }.values.toList())
                        }
                        lastPublish = System.currentTimeMillis()
                    }
                }
                updateIndex { current ->
                    val byId = current.tracks.associateBy { it.id }
                    val retained = current.tracks.filter { it.downloadedFrom != null || it.filePath in current.files || unavailable.any { root -> Path.of(it.filePath).startsWith(root) } }
                    current.copy(tracks = (retained + scanned.map { track ->
                        byId[track.id]?.let(track::withLibraryState) ?: track
                    }).distinctBy { it.id })
                }
                cacheTracks(mutableState.value.index.tracks)
                mutableState.update { it.copy(message = if (unavailable.isNotEmpty()) "Some music folders are unavailable. Their library entries have been kept." else null) }
            } catch (cancelled: CancellationException) { throw cancelled }
            catch (_: Exception) { mutableState.update { it.copy(message = "Couldn't finish scanning. Check the selected folders and try again.") } }
            finally { if (generation == scanGeneration.get()) mutableState.update { it.copy(scanning = false) } }
        }
    }

    fun readDownloadedTrack(file: File, track: PlaybackRequestTrack): DesktopLibraryTrack {
        val tagged = readTrack(file)
        val album = track.album?.takeIf { it.title.isNotBlank() } ?: tagged.albumMetadata()
        return tagged.copy(
            title = track.title, artists = track.artists.ifEmpty { tagged.artists }, album = album?.title,
            durationMs = track.durationMs ?: tagged.durationMs, downloadedFrom = track.copy(album = album),
        )
    }

    private fun readTrack(file: File): DesktopLibraryTrack {
        val id = file.toURI().toString()
        val base = DesktopLibraryTrack(id, file.path, file.nameWithoutExtension, modifiedAt = file.lastModified(),
            bytes = file.length(), albumOrderTagsChecked = true)
        return try {
            FFmpegFrameGrabber(file).use { grabber ->
                grabber.start()
                val tags = grabber.metadata.entries.associate { it.key.lowercase() to it.value }
                val cover = embeddedArtwork(grabber, file) ?: listOf("cover.jpg", "folder.jpg", "cover.png", "folder.png")
                    .map { File(file.parentFile, it) }.firstOrNull { it.isFile }?.path
                base.copy(title = tags["title"]?.takeIf { it.isNotBlank() } ?: base.title,
                    artists = (tags["artist"] ?: tags["album_artist"])?.split(';')?.map(String::trim)?.filter(String::isNotBlank).orEmpty(),
                    album = tags["album"]?.trim()?.takeIf(String::isNotEmpty), durationMs = (grabber.lengthInTime / 1_000).takeIf { it > 0 }, artworkPath = cover,
                    albumArtist = tags["album_artist"]?.trim()?.takeIf(String::isNotEmpty),
                    discNumber = tags.albumTagNumber("disc", "disk", "discnumber"),
                    trackNumber = tags.albumTagNumber("track", "tracknumber"),
                    lyricsText = (tags["lyrics"] ?: tags["unsyncedlyrics"])?.take(100_000))
            }
        } catch (error: Exception) {
            if (Thread.currentThread().isInterrupted) throw CancellationException("Scanning cancelled", error)
            base
        }
}

private fun Map<String, String>.albumTagNumber(vararg keys: String): Int? =
    keys.firstNotNullOfOrNull { get(it)?.substringBefore('/')?.trim()?.toIntOrNull()?.takeIf { number -> number > 0 } }
    private fun embeddedArtwork(grabber: FFmpegFrameGrabber, file: File): String? {
        val context = grabber.formatContext ?: return null
        for (index in 0 until context.nb_streams()) {
            val stream = context.streams(index)
            val packet = stream.attached_pic()
            val size = packet.size()
            if (size <= 0 || size > 4 * 1024 * 1024 || packet.data() == null) continue
            val bytes = ByteArray(size)
            packet.data().get(bytes)
            artworkDirectory.mkdirs()
            val digest = MessageDigest.getInstance("SHA-256").digest("${file.path}:${file.lastModified()}".toByteArray()).joinToString("") { "%02x".format(it) }
            val cover = File(artworkDirectory, "$digest.${if (bytes.firstOrNull() == 0x89.toByte()) "png" else "jpg"}")
            cover.writeBytes(bytes)
            return cover.path
        }
        return null
    }

    fun close() = scope.cancel()

    companion object {
        val AUDIO_EXTENSIONS = setOf("mp3", "m4a", "aac", "flac", "wav", "webm", "ogg", "opus", "wma", "aiff", "aif", "alac", "ape")
        private val playlistImageName = Regex("playlist-[0-9a-f-]{36}\\.png")
    }
}
