package com.convx.music.client.desktop

import dev.nucleusframework.macoscompose.components.DialogSize
import dev.nucleusframework.macoscompose.components.SmallDialog as NucleusDialog
import dev.nucleusframework.macoscompose.components.ColumnWidth
import dev.nucleusframework.macoscompose.components.IconButton as NucleusIconButton
import dev.nucleusframework.macoscompose.components.IconButtonStyle
import dev.nucleusframework.macoscompose.components.PushButton
import dev.nucleusframework.macoscompose.components.PushButtonStyle
import dev.nucleusframework.macoscompose.components.Scaffold as NucleusScaffold
import dev.nucleusframework.macoscompose.components.Sidebar as NucleusSidebar
import dev.nucleusframework.macoscompose.components.SidebarItem as NucleusSidebarItem
import dev.nucleusframework.macoscompose.components.Switch as NucleusSwitch
import dev.nucleusframework.macoscompose.components.TextField as NucleusTextField
import dev.nucleusframework.macoscompose.components.TitleBar

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.BasicText as ComposeText
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import sh.calvin.reorderable.ReorderableItem
import sh.calvin.reorderable.rememberReorderableLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.withFrameNanos
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.hoverable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsHoveredAsState
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.foundation.VerticalScrollbar
import androidx.compose.foundation.rememberScrollbarAdapter
import androidx.compose.foundation.ScrollbarStyle
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.togetherWith
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.core.tween
import com.convx.music.lyrics.LyricsQuery
import com.convx.music.playback.presentation.LyricsStateHolder
import com.convx.music.playback.presentation.PlaybackLyrics
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.collect
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.focus.onFocusChanged
import coil3.compose.AsyncImage
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kyant.backdrop.backdrops.LayerBackdrop
import com.kyant.backdrop.backdrops.layerBackdrop
import com.kyant.backdrop.backdrops.rememberLayerBackdrop
import com.convx.music.playback.PlaybackRepeatMode
import com.convx.music.playback.PlaybackPhase
import com.convx.music.playback.PlaybackSnapshot
import com.convx.music.playback.PlaybackTrackSnapshot
import com.convx.music.playback.PlaybackQueueController
import com.convx.music.playback.PlaybackQueueSnapshot
import com.convx.music.designsystem.ConvxDesignTokens
import zone.ien.hig.glass.LiquidGlassMaterials
import zone.ien.hig.glass.liquidGlass
import androidx.compose.animation.core.EaseOutCubic
import dev.chrisbanes.haze.HazeInput
import dev.chrisbanes.haze.HazeProgressive
import dev.chrisbanes.haze.blur.HazeBlurStyle
import dev.chrisbanes.haze.blur.hazeBlur
import dev.chrisbanes.haze.hazeSource
import dev.chrisbanes.haze.blur.materials.HazeMaterials
import dev.chrisbanes.haze.rememberHazeState
import com.convx.music.catalog.CatalogId
import com.convx.music.playback.PlaybackQueueOrigin
import com.convx.music.playback.presentation.PlaybackPlayerMorph
import com.convx.music.ui.ios.foundation.ProvideIosTheme
import com.convx.music.ui.ios.foundation.lightIosColors
import com.convx.music.ui.ios.foundation.darkIosColors
import com.convx.music.ui.ios.foundation.iosTypography
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Density
import com.convx.music.playback.presentation.PlaybackFullPlayer
import com.convx.music.playback.presentation.PlaybackEqualizerSheet
import com.convx.music.playback.presentation.PlaybackSharedElements
import com.convx.music.playback.presentation.PlaybackSettingsStateHolder
import com.convx.music.playback.presentation.PlaybackSleepTimerSheet
import com.composables.sfsymbols.SfRenderingMode
import com.composables.sfsymbols.SfSymbol
import com.composables.sfsymbols.SfSymbolIcon
import com.composables.sfsymbols.SfWeight
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import org.koin.compose.koinInject
import java.awt.EventQueue
import java.awt.Frame
import java.awt.MouseInfo
import java.awt.Window as AwtWindow
import dev.nucleusframework.window.windowDragArea
import kotlin.math.roundToInt

private val DesktopSidebarWidth = 260.dp
private val WindowsWorkspaceRailWidth = 190.dp
private val WindowsFeatureRailWidth = 80.dp
private val SidePanelShape = RoundedCornerShape(ConvxDesignTokens.Metrics.SidebarCorner)
private val SideRowShape = RoundedCornerShape(7.dp)
private val PlayerShape = RoundedCornerShape(percent = 50)

internal data class DesktopCompactPlayback(
    val track: PlaybackTrackSnapshot? = null,
    val phase: PlaybackPhase = PlaybackPhase.IDLE,
    val playWhenReady: Boolean = false,
    val isPlaying: Boolean = false,
    val mediaItemCount: Int = 0,
    val repeatMode: PlaybackRepeatMode = PlaybackRepeatMode.OFF,
    val shuffleEnabled: Boolean = false,
    val canSkipPrevious: Boolean = false,
    val canSkipNext: Boolean = false,
    val errorMessage: String? = null,
)

private fun PlaybackSnapshot.toDesktopCompactPlayback() = DesktopCompactPlayback(
    track = track,
    phase = phase,
    playWhenReady = playWhenReady,
    isPlaying = isPlaying,
    mediaItemCount = mediaItemCount,
    repeatMode = repeatMode,
    shuffleEnabled = shuffleEnabled,
    canSkipPrevious = canSkipPrevious,
    canSkipNext = canSkipNext,
    errorMessage = errorMessage,
)

internal enum class DesktopDestination(val title: String, val icon: DesktopGlyphKind) {
    SEARCH("Search", DesktopGlyphKind.SEARCH),
    SONGS("Songs", DesktopGlyphKind.MUSIC_NOTE),
    LIKED("Favourite Songs", DesktopGlyphKind.FAVORITED),
    PLAYLISTS("All Playlists", DesktopGlyphKind.PLAYLIST),
    CHARTS("Charts", DesktopGlyphKind.CHARTS),
    LIBRARY("Recently Added", DesktopGlyphKind.HISTORY),
    ALBUMS("Albums", DesktopGlyphKind.ALBUM),
    ARTISTS("Artists", DesktopGlyphKind.ARTIST),
    HISTORY("History", DesktopGlyphKind.HISTORY),
    LOCAL_MUSIC("Local Music", DesktopGlyphKind.FOLDER),
    DOWNLOADS("Downloads", DesktopGlyphKind.DOWNLOAD),
    SETTINGS("Settings", DesktopGlyphKind.SETTINGS),
}

private enum class DesktopSidePanel { NONE, QUEUE, LYRICS }

@Composable
fun ConvxDesktopShell(
    windowsNativeSidebar: Boolean = false,
    micaBackdropActive: Boolean = false,
    windowsHostWindow: AwtWindow? = null,
    onCloseWindow: () -> Unit = {},
    onMinimizeWindow: () -> Unit = {},
    onZoomWindow: () -> Unit = {},
) {
    val holder = koinInject<PlaybackSettingsStateHolder>()
    val preferences by holder.state.collectAsState()
    val appearance = preferences.appearance
    val dark = if (appearance.followSystemTheme) isSystemInDarkTheme() else preferences.darkTheme
    val font = rememberDesktopFont(appearance)
    val base = if (dark) darkIosColors(Color(appearance.accentArgb)) else lightIosColors(Color(appearance.accentArgb))
    val background = (if (dark) appearance.darkBackgroundArgb else appearance.lightBackgroundArgb)?.let { Color(it) } ?: if (dark) Color(0xFF1F1F1F) else Color.White
    val foreground = (if (dark) appearance.darkTextArgb else appearance.lightTextArgb)?.let { Color(it) } ?: if (dark) Color(0xFFE6E6E6) else Color(0xFF242424)
    val density = LocalDensity.current
    CompositionLocalProvider(LocalDensity provides Density(density.density, density.fontScale * appearance.fontScale),
        LocalDesktopReducedMotion provides preferences.reducedMotion) {
        ProvideIosTheme(base.copy(systemBackground = background, label = foreground,
            secondarySystemBackground = if (dark) Color(0xFF292929) else Color(0xFFF2F2F7)), iosTypography(font)) {
            DesktopNucleusTheme(appearance.glassEnabled, preferences.reducedMotion, micaBackdropActive) {
                DesktopContextMenuHost {
                    DesktopWorkspace(windowsNativeSidebar, micaBackdropActive, windowsHostWindow, onCloseWindow, onMinimizeWindow, onZoomWindow)
                }
            }
        }
    }
}

@Composable
private fun DesktopWorkspace(
    windowsNativeSidebar: Boolean,
    micaBackdropActive: Boolean,
    windowsHostWindow: AwtWindow?,
    onCloseWindow: () -> Unit,
    onMinimizeWindow: () -> Unit,
    onZoomWindow: () -> Unit,
) {
    val palette = desktopPalette()
    val playbackController = koinInject<DesktopMusicController>()
    val settings = koinInject<PlaybackSettingsStateHolder>()
    val preferences by settings.state.collectAsState()
    val localLibrary: DesktopMediaLibrary = koinInject()
    val diy: DesktopDiyStateHolder = koinInject()
    val localPages: DesktopLocalLibraryStateHolder = koinInject()
    val localPage by localPages.state.collectAsState()
    val destination = when (val route = localPage.route) {
        is DesktopLocalRoute.Collection -> route.destination
        is DesktopLocalRoute.Album, is DesktopLocalRoute.CustomAlbum -> DesktopDestination.ALBUMS
        is DesktopLocalRoute.Artist -> DesktopDestination.ARTISTS
        is DesktopLocalRoute.Playlist -> DesktopDestination.PLAYLISTS
        is DesktopLocalRoute.Folder -> DesktopDestination.LOCAL_MUSIC
    }
    val query by localPages.toolbarQuery.collectAsState("")
    var libraryDialog by remember { mutableStateOf<DesktopLibraryDialog?>(null) }
    var sidePanel by remember { mutableStateOf(DesktopSidePanel.NONE) }
    val backdrop = rememberLayerBackdrop()
    fun openLibraryDialog(dialog: DesktopLibraryDialog) { libraryDialog = dialog }
    fun submitSearch(value: String) {
        localPages.show(DesktopDestination.SEARCH, value.trim())
        settings.recordSearch(value)
    }
    val listeningClock = remember(playbackController, localLibrary) { DesktopListeningClock() }
    LaunchedEffect(playbackController, localLibrary) {
        var lastPlaybackId: Long? = null
        playbackController.playbackSnapshot.collect { snapshot ->
            listeningClock.update(snapshot, System.nanoTime() / 1_000_000L)?.let { time ->
                withContext(NonCancellable) { localLibrary.recordListeningTime(time.id, time.millis) }
            }
            val track = snapshot.track
            if (snapshot.isPlaying && track != null && snapshot.playbackId != lastPlaybackId) {
                lastPlaybackId = snapshot.playbackId
                localLibrary.recordPlayed(track.playbackRequest(snapshot.durationMs))
            }
        }
    }
    DisposableEffect(playbackController, localPages, settings) {
        onDispose {
            listeningClock.update(PlaybackSnapshot.EMPTY, System.nanoTime() / 1_000_000L)?.let { time ->
                runBlocking { localLibrary.recordListeningTime(time.id, time.millis) }
            }
            playbackController.close()
            settings.close()
            localPages.close()
            localLibrary.close()
            diy.close()
        }
    }
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val captionControls = dev.nucleusframework.macoscompose.components.LocalWindowControlTrailingInset.current
        val frameTop = if (captionControls != Dp.Unspecified && captionControls > 0.dp) 52.dp else 0.dp
        val outer = 0.dp
        val sidebarWidth = if (preferences.appearance.sidebarWidth == com.convx.music.playback.AppearanceSettings().sidebarWidth)
            if (maxWidth < 1100.dp) 200.dp else 246.dp
        else preferences.appearance.sidebarWidth.dp
        val panelWidth = minOf(300.dp, maxWidth * .34f)
        val panelMotion = androidx.compose.animation.core.CubicBezierEasing(.215f, .61f, .355f, 1f)
        val panelSpace by animateDpAsState(if (sidePanel == DesktopSidePanel.NONE) 0.dp else panelWidth + outer,
            tween(if (preferences.reducedMotion) 0 else 300, easing = panelMotion), label = "DesktopSidePanelSpace")
        val contentOrigin = sidebarWidth + outer * 2
        val playerGutter = if (maxWidth - contentOrigin - panelSpace < 600.dp) 16.dp else 40.dp
        val contentWidth = (maxWidth - contentOrigin - outer - panelSpace - playerGutter * 2).coerceAtLeast(0.dp)
        val playerWidth = minOf(668.dp, (contentWidth - 24.dp).coerceAtLeast(420.dp), contentWidth)
        val playerStart = contentOrigin + playerGutter + (contentWidth - playerWidth) / 2f
        val container = RoundedCornerShape(preferences.appearance.containerCornerRadius.coerceAtLeast(18f).dp)
        NucleusScaffold(
            modifier = Modifier.fillMaxSize(),
            containerColor = palette.background,
            sidebarWidth = ColumnWidth.Fixed(sidebarWidth),
            sidebar = {
                DesktopSidebar(
                    selected = destination, onDestinationSelected = { localPages.show(it) },
                    micaBackdropActive = micaBackdropActive, glass = preferences.appearance.glassEnabled, localPlaylists = localPage.playlists,
                    localPages = localPages, onLibraryDialog = ::openLibraryDialog,
                    modifier = Modifier.width(sidebarWidth).fillMaxHeight(),
                )
            },
            titleBar = null,
        ) { insets ->
            Box(Modifier.fillMaxSize().padding(insets).background(palette.background)) {
                Box(Modifier.fillMaxSize().layerBackdrop(backdrop)) {
                    if (destination == DesktopDestination.SETTINGS) {
                        DesktopSettingsPage(settings, koinInject(), Modifier.fillMaxSize().padding(top = 64.dp))
                    } else {
                        DesktopLocalLibraryScreen(localPages, ::openLibraryDialog, Modifier.fillMaxSize(),
                            recentSearches = preferences.recentSearches, onRecentSearch = ::submitSearch, topInset = 64.dp)
                    }
                }
                DesktopSearchToolbar(query,
                    onQueryChange = { localPages.show(DesktopDestination.SEARCH, it) },
                    onSubmit = { submitSearch(query) },
                    canGoBack = localPage.canGoBack, onBack = localPages::goBack,
                    canGoForward = localPage.canGoForward, onForward = localPages::goForward,
                    onReload = { localLibrary.rescan() }, backdrop = backdrop, glass = preferences.appearance.glassEnabled,
                    onCloseWindow = onCloseWindow, onMinimizeWindow = onMinimizeWindow, onZoomWindow = onZoomWindow)
            }
        }
        DesktopPlaybackOverlay(
             playbackController, settings,
            playerStart, playerWidth, backdrop, Modifier.fillMaxSize(),
            sidePanel = sidePanel, onSidePanelChange = { sidePanel = it }, panelWidth = panelWidth, topInset = frameTop,
            panelSpace = panelSpace, window = windowsHostWindow, onCloseWindow = onCloseWindow,
            micaBackdropActive = micaBackdropActive,
        )
        if (windowsNativeSidebar && windowsHostWindow != null) {
            DesktopWindowResizeEdges(windowsHostWindow)
        }
        libraryDialog?.let { dialog ->
            DesktopLibraryDialogContent(dialog, localPages, localPage.media.index, localPage.playlists) { libraryDialog = null }
        }
    }
}

@Composable
private fun DesktopPlaybackOverlay(
    playbackController: DesktopMusicController,
    settingsStateHolder: PlaybackSettingsStateHolder,
    playerStart: Dp,
    playerWidth: Dp,
    backdrop: LayerBackdrop,
    modifier: Modifier = Modifier,
    sidePanel: DesktopSidePanel,
    onSidePanelChange: (DesktopSidePanel) -> Unit,
    panelWidth: Dp,
    topInset: Dp,
    panelSpace: Dp,
    window: AwtWindow?,
    onCloseWindow: () -> Unit,
    micaBackdropActive: Boolean,
) {
    val palette = desktopPalette()
    val lyrics: LyricsStateHolder = koinInject()
    val settings by settingsStateHolder.state.collectAsState()
    val showLyrics = sidePanel == DesktopSidePanel.LYRICS
    val lyricPosition = remember { mutableLongStateOf(0L) }
    LaunchedEffect(playbackController, lyrics, showLyrics, settings.localMode, settings.lyricsProviderId) {
        if (!showLyrics) return@LaunchedEffect
        val provider = if (settings.localMode) DesktopLocalLyricsSource.ID
            else settings.lyricsProviderId?.takeIf { id -> lyrics.sources.any { it.id == id } }
        var lastQuery: LyricsQuery? = null
        playbackController.playbackSnapshot.collectLatest { snapshot ->
            val track = snapshot.track
            val nextQuery = track?.let { LyricsQuery(it.id, it.title, it.artists.joinToString(), snapshot.durationMs ?: 0L) }
            if (nextQuery != lastQuery) {
                lastQuery = nextQuery
                lyrics.load(nextQuery, provider)
            }
            lyricPosition.longValue = snapshot.positionMs
            if (snapshot.isPlaying) {
                var startFrame = 0L
                while (true) withFrameNanos { frame ->
                    if (startFrame == 0L) startFrame = frame
                    lyricPosition.longValue = (snapshot.positionMs + (frame - startFrame) / 1_000_000L)
                        .coerceAtMost(snapshot.durationMs ?: Long.MAX_VALUE)
                }
            }
        }
    }
    DisposableEffect(lyrics) { onDispose(lyrics::close) }
    val compactPlayback by remember(playbackController) {
        playbackController.playbackSnapshot
            .map(PlaybackSnapshot::toDesktopCompactPlayback)
            .distinctUntilChanged()
    }.collectAsState(DesktopCompactPlayback())
    val media: DesktopMediaLibrary = koinInject()
    val mediaState by media.state.collectAsState()
    val currentTrack = compactPlayback.track
    val trackId = currentTrack?.let { CatalogId(it.providerId, it.id) }
    val localTrack = remember(mediaState.index.tracks, trackId) {
        trackId?.let { id -> mediaState.index.tracks.firstOrNull { it.playbackCatalogId() == id } }
    }
    val favorites = remember(mediaState.index.favoriteTracks, mediaState.index.tracks) { mediaState.index.favoriteCatalogIds() }
    val liked = localTrack?.favorite == true || trackId in favorites
    val likeEnabled = localTrack != null || currentTrack?.providerId?.isExternalDesktopProvider() == true
    val toggleLike: () -> Unit = {
        if (localTrack != null) media.setFavorite(localTrack.id, !liked)
        else if (likeEnabled) currentTrack?.let {
            val track = it.playbackRequest(playbackController.playbackSnapshot.value.durationMs)
            media.setFavoriteTrack(track.catalogTrack(), !liked)
        }
    }
    val settingsError by settingsStateHolder.errorMessage.collectAsState()
    val sleepTimer = remember(playbackController) { requireNotNull(playbackController.sleepTimer) }
    val sleepTimerState by sleepTimer.state.collectAsState()
    val queue by playbackController.queueSnapshot.collectAsState()
    val showQueue = sidePanel == DesktopSidePanel.QUEUE
    var showSleepTimer by remember { mutableStateOf(false) }
    var showFullPlayer by remember { mutableStateOf(false) }
    var showEqualizer by remember { mutableStateOf(false) }

    Box(modifier) {
        if (compactPlayback.track == null) {
            DesktopMiniPlayer(compactPlayback, playbackController, backdrop, false, {}, {}, PlaybackSharedElements(),
                { onSidePanelChange(if (showQueue) DesktopSidePanel.NONE else DesktopSidePanel.QUEUE) },
                {}, false, {}, settings.appearance, settings.reducedMotion, false, false, {},
                modifier = Modifier.align(Alignment.BottomStart).padding(start = playerStart, bottom = 18.dp).width(playerWidth).height(56.dp))
        }
        if (compactPlayback.track != null) {
            PlaybackPlayerMorph(
                trackId = compactPlayback.track?.id,
                expanded = showFullPlayer,
                onExpand = { showFullPlayer = true },
                onCollapse = { showFullPlayer = false },
                modifier = Modifier.fillMaxSize().padding(top = topInset),
                animationsEnabled = !settings.reducedMotion,
                dragGesturesEnabled = false,
                compactContent = { elements, expand ->
                    DesktopMiniPlayer(
                        playback = compactPlayback, controller = playbackController, backdrop = backdrop,
                        crossfadeEnabled = settings.transitionMode != com.convx.music.playback.PlaybackTransitionMode.OFF,
                        onToggleCrossfade = { settingsStateHolder.setCrossfadeEnabled(!settings.crossfadeEnabled) },
                        onExpand = expand, sharedElements = elements,
                        onQueueClick = { onSidePanelChange(if (showQueue) DesktopSidePanel.NONE else DesktopSidePanel.QUEUE) },
                        onLyricsClick = { onSidePanelChange(if (showLyrics) DesktopSidePanel.NONE else DesktopSidePanel.LYRICS) },
                        sleepTimerActive = sleepTimerState.isActive, onSleepTimerClick = { showSleepTimer = true },
                        appearance = settings.appearance,
                        reducedMotion = settings.reducedMotion,
                        liked = liked,
                        likeEnabled = likeEnabled,
                        onToggleLike = toggleLike,
                        modifier = Modifier.align(Alignment.BottomStart).padding(start = playerStart, bottom = 18.dp).width(playerWidth).height(56.dp),
                    )
                },
                expandedContent = { elements, collapse ->
                    DesktopFullPlayerOverlay(
                        controller = playbackController, sleepTimerActive = sleepTimerState.isActive,
                        crossfadeEnabled = settings.transitionMode == com.convx.music.playback.PlaybackTransitionMode.CROSSFADE,
                        autoMixEnabled = settings.transitionMode == com.convx.music.playback.PlaybackTransitionMode.AUTO_MIX,
                        crossfadeAvailable = true, crossfadeLocked = settings.bitPerfectEnabled,
                        equalizerEnabled = settings.equalizerEnabled, equalizerLocked = settings.bitPerfectEnabled,
                        playbackSettingsError = settingsError, sharedElements = elements,
                        onToggleCrossfade = { settingsStateHolder.setCrossfadeEnabled(!settings.crossfadeEnabled) },
                        onToggleAutoMix = { settingsStateHolder.setAutoMixEnabled(!settings.autoMixEnabled) },
                        onOpenEqualizer = { showEqualizer = true }, onCollapse = collapse,
                        onOpenQueue = { onSidePanelChange(if (showQueue) DesktopSidePanel.NONE else DesktopSidePanel.QUEUE) },
                        onOpenLyrics = { onSidePanelChange(if (showLyrics) DesktopSidePanel.NONE else DesktopSidePanel.LYRICS) },
                        onOpenSleepTimer = { showSleepTimer = true },
                        liked = liked, likeEnabled = likeEnabled, onToggleLike = toggleLike,
                        modifier = Modifier.fillMaxSize().padding(end = panelSpace, top = if (window != null) 44.dp else 0.dp),
                         headerModifier = Modifier.windowDragArea(),
                    )
                },
            )
        }

        if (showFullPlayer && window != null) {
            Row(Modifier.align(Alignment.TopStart).fillMaxWidth().height(44.dp)
                 .background(palette.background).windowDragArea().padding(start = 20.dp, end = 154.dp),
                verticalAlignment = Alignment.CenterVertically) {
                 Text(DESKTOP_APP_NAME, color = palette.muted, fontSize = 12.sp)
                Spacer(Modifier.weight(1f))
                DesktopIconButton(DesktopGlyphKind.LYRICS, "Show lyrics", selected = showLyrics, onClick = { onSidePanelChange(if (showLyrics) DesktopSidePanel.NONE else DesktopSidePanel.LYRICS) })
            }
        }
        AnimatedVisibility(
            visible = showQueue,
            modifier = Modifier.align(Alignment.TopEnd).padding(top = topInset),
            enter = if (settings.reducedMotion) fadeIn(tween(0)) else slideInHorizontally(tween(300, easing = androidx.compose.animation.core.CubicBezierEasing(.215f, .61f, .355f, 1f))) { it } + fadeIn(tween(180)),
            exit = if (settings.reducedMotion) fadeOut(tween(0)) else slideOutHorizontally(tween(300, easing = androidx.compose.animation.core.CubicBezierEasing(.215f, .61f, .355f, 1f))) { it } + fadeOut(tween(160)),
        ) {
            DesktopQueuePanel(
                queue = queue,
                controller = playbackController,
                onDismiss = { onSidePanelChange(DesktopSidePanel.NONE) },
                backdrop = backdrop,
                micaBackdropActive = micaBackdropActive,
                glass = settings.appearance.glassEnabled,
                modifier = Modifier.width(panelWidth).fillMaxHeight(),
            )
        }
        AnimatedVisibility(
            visible = showLyrics,
            modifier = Modifier.align(Alignment.TopEnd).padding(top = topInset),
            enter = if (settings.reducedMotion) fadeIn(tween(0)) else slideInHorizontally(tween(300, easing = androidx.compose.animation.core.CubicBezierEasing(.215f, .61f, .355f, 1f))) { it } + fadeIn(tween(180)),
            exit = if (settings.reducedMotion) fadeOut(tween(0)) else slideOutHorizontally(tween(300, easing = androidx.compose.animation.core.CubicBezierEasing(.215f, .61f, .355f, 1f))) { it } + fadeOut(tween(160)),
        ) {
            Column(
                Modifier.width(panelWidth).fillMaxHeight()
                    .then(if (settings.appearance.glassEnabled) Modifier.desktopGlass(backdrop, RoundedCornerShape(0.dp),
                        LiquidGlassMaterials.MiniPlayer.copy(tint = palette.surface.copy(alpha = .6f),
                            blurRadius = 16.dp, saturation = 2.2f, refractionAmount = 0.dp)) else Modifier.background(palette.surface))
                    .drawBehind { drawLine(palette.separator, Offset.Zero, Offset(0f, size.height), 1.dp.toPx()) }.padding(24.dp),
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                PlaybackLyrics(lyrics, { com.convx.music.playback.presentation.lyricDisplayPosition(lyricPosition.longValue, settings.lyricsOffsetMs) },
                    playbackController::seekTo, Modifier.weight(1f), fontSize = settings.lyricsFontSize,
                    animationsEnabled = !settings.reducedMotion, textColor = palette.foreground,
                    onProviderSelected = settingsStateHolder::setLyricsProvider, providersEnabled = !settings.localMode,
                    inactiveBlur = 1.3f, offsetMs = settings.lyricsOffsetMs, headerAction = { DesktopIconButton(DesktopGlyphKind.REMOVE, "Close lyrics", controlSize = 26.dp,
                        onClick = { onSidePanelChange(DesktopSidePanel.NONE) }) })
            }
        }

        if (showSleepTimer) {
            DesktopSleepTimerOverlay(
                controller = playbackController,
                timer = sleepTimer,
                onDismissRequest = { showSleepTimer = false },
            )
        }

        if (showEqualizer) {
            DesktopEqualizerDialog(settings, settingsStateHolder, settingsError) { showEqualizer = false }
        }


    }
}

@Composable
private fun DesktopFullPlayerOverlay(
    controller: DesktopMusicController,
    sleepTimerActive: Boolean,
    crossfadeEnabled: Boolean,
    autoMixEnabled: Boolean,
    crossfadeAvailable: Boolean,
    crossfadeLocked: Boolean,
    equalizerEnabled: Boolean,
    equalizerLocked: Boolean,
    playbackSettingsError: String?,
    sharedElements: PlaybackSharedElements,
    onToggleCrossfade: () -> Unit,
    onToggleAutoMix: () -> Unit,
    onOpenEqualizer: () -> Unit,
    onCollapse: () -> Unit,
    onOpenQueue: () -> Unit,
    onOpenLyrics: () -> Unit,
    onOpenSleepTimer: () -> Unit,
    liked: Boolean,
    likeEnabled: Boolean,
    onToggleLike: () -> Unit,
    modifier: Modifier = Modifier,
    headerModifier: Modifier = Modifier,
) {
    val palette = desktopPalette()
    val playback by controller.playbackSnapshot.collectAsState()
    DesktopExpandedPlayer(
        controller = controller, shared = sharedElements,
        crossfade = crossfadeEnabled, autoMix = autoMixEnabled, sleepTimer = sleepTimerActive,
        onCrossfade = onToggleCrossfade, onAutoMix = onToggleAutoMix,
        onEqualizer = onOpenEqualizer, onSleepTimer = onOpenSleepTimer,
        onQueue = onOpenQueue, onCollapse = onCollapse,
        onLyrics = onOpenLyrics,
        liked = liked, likeEnabled = likeEnabled, onToggleLike = onToggleLike,
        headerModifier = headerModifier, modifier = modifier,
    )
}

@Composable
private fun DesktopSleepTimerOverlay(
    controller: DesktopMusicController,
    timer: com.convx.music.playback.PlaybackSleepTimer,
    onDismissRequest: () -> Unit,
) {
    DesktopSleepTimerDialog(timer, onDismissRequest)
}

@Composable
private fun DesktopBackdrop() {
    val palette = desktopPalette()
    Box(Modifier.fillMaxSize().background(palette.background))
}

private fun Modifier.desktopGlass(
    backdrop: LayerBackdrop,
    shape: RoundedCornerShape,
    material: zone.ien.hig.glass.LiquidGlassMaterial,
): Modifier = clip(shape).liquidGlass(backdrop, shape, material)

@Composable
private fun DesktopSidebar(
    selected: DesktopDestination,
    onDestinationSelected: (DesktopDestination) -> Unit,
    micaBackdropActive: Boolean,
    glass: Boolean,
    localPlaylists: List<com.convx.music.library.PlaylistSummary>,
    localPages: DesktopLocalLibraryStateHolder,
    onLibraryDialog: (DesktopLibraryDialog) -> Unit,
    modifier: Modifier = Modifier,
) {
    val palette = desktopPalette()
    val library = listOf(DesktopDestination.LIBRARY, DesktopDestination.ARTISTS, DesktopDestination.ALBUMS, DesktopDestination.SONGS)
    val sidebarMaterial = dev.nucleusframework.macoscompose.components.LocalSidebarGlassRegionFactory.current
    val sidebarBackdrop = rememberLayerBackdrop()
    val sidebarHazeState = rememberHazeState()
    Column(modifier.then(sidebarMaterial?.invoke(0.dp) ?: Modifier).background(if (micaBackdropActive) Color.Transparent
        else if (palette.dark) Color(0xFF27262B).copy(alpha = .84f) else Color(0xFFEDE9E6).copy(alpha = .78f))
        .drawBehind { drawLine(palette.separator.copy(alpha = .4f), Offset(size.width, 0f), Offset(size.width, size.height), .5.dp.toPx()) }) {
         Row(Modifier.fillMaxWidth().height(66.dp).windowDragArea().padding(start = 16.dp, end = 10.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceBetween) {
             androidx.compose.foundation.text.BasicText(DESKTOP_APP_NAME, style = androidx.compose.ui.text.TextStyle(
                fontFamily = com.convx.music.designsystem.convxWordmarkFontFamily(), color = palette.foreground,
                fontSize = 23.sp, fontWeight = FontWeight.SemiBold, letterSpacing = (-1).sp))
        }
        Box(Modifier.weight(1f).fillMaxWidth()) {
            Column(Modifier.fillMaxSize().then(if (glass) Modifier.layerBackdrop(sidebarBackdrop).hazeSource(sidebarHazeState) else Modifier)
                .verticalScroll(rememberScrollState()).padding(start = 10.dp, end = 10.dp, bottom = 144.dp)) {
                SidebarItem(DesktopDestination.SEARCH, selected == DesktopDestination.SEARCH) { onDestinationSelected(DesktopDestination.SEARCH) }
                SidebarSectionTitle("Library")
                library.forEach { item -> SidebarItem(item, selected == item) { onDestinationSelected(item) } }
                SidebarSectionTitle("Playlists")
                listOf(DesktopDestination.PLAYLISTS, DesktopDestination.LIKED).forEach { item ->
                    SidebarItem(item, selected == item) { onDestinationSelected(item) }
                }
                localPlaylists.forEach { playlist ->
                    DesktopPlaylistMenu(playlist, localPages, onLibraryDialog) { onContextMenu ->
                        Row(Modifier.fillMaxWidth().height(34.dp).clip(SideRowShape)
                            .desktopInteractive(hoverColor = palette.foreground.copy(alpha = .06f),
                                onContextMenu = onContextMenu) { localPages.openPlaylist(playlist.id) }
                            .padding(horizontal = 12.dp), verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(9.dp)) {
                            DesktopLocalPlaylistCover(playlist.id, Modifier.size(23.dp), playlist.artworkUrls.firstOrNull())
                            Text(playlist.name, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        }
                    }
                }
                Spacer(Modifier.height(16.dp))
                SidebarItem(DesktopDestination.HISTORY, selected == DesktopDestination.HISTORY) { onDestinationSelected(DesktopDestination.HISTORY) }
                SidebarItem(DesktopDestination.CHARTS, selected == DesktopDestination.CHARTS) { onDestinationSelected(DesktopDestination.CHARTS) }
            }
            Box(Modifier.align(Alignment.BottomCenter).fillMaxWidth()) {
                if (glass) {
                // Progressive blur under the glass edge: sharp where items scroll
                // out, ramping to the full glass further down.
                val hazeStyle = HazeMaterials.ultraThin().then {
                    backgroundColor(palette.surface)
                    noiseFactor(0f)
                    progressive(HazeProgressive.verticalGradient(
                        startIntensity = 0f, endIntensity = 1f, easing = EaseOutCubic))
                }
                Box(Modifier.matchParentSize().hazeBlur(input = HazeInput.Sources(sidebarHazeState), style = hazeStyle))
                Box(Modifier.matchParentSize()
                    .graphicsLayer { compositingStrategy = CompositingStrategy.Offscreen }
                    .drawWithContent {
                        drawContent()
                        drawRect(Brush.verticalGradient(0f to Color.Transparent, .25f to Color.White, 1f to Color.White), blendMode = BlendMode.DstIn)
                    }
                    .desktopGlass(sidebarBackdrop, RoundedCornerShape(0.dp), LiquidGlassMaterials.MiniPlayer.copy(
                        tint = palette.surface.copy(alpha = .78f), blurRadius = 24.dp, saturation = 1.5f,
                        refractionAmount = 0.dp, chromaticAberration = false)))
                } else {
                    Box(Modifier.matchParentSize().background(palette.surface))
                }
                Column(Modifier.fillMaxWidth().padding(top = 20.dp)) {
                    Column(Modifier.fillMaxWidth().padding(horizontal = 10.dp, vertical = 6.dp)) {
                         listOf(DesktopDestination.LOCAL_MUSIC, DesktopDestination.DOWNLOADS, DesktopDestination.SETTINGS).forEach { item ->
                             SidebarItem(item, selected == item) { onDestinationSelected(item) }
                         }
                    }
                }
            }
        }
    }
}

@Composable
private fun SidebarSectionTitle(text: String) {
    val palette = desktopPalette()
    Text(
        text,
        color = palette.foreground.copy(alpha = 0.58f),
        fontSize = 12.sp,
        fontWeight = FontWeight.SemiBold,
        modifier = Modifier.padding(start = 7.dp, top = 14.dp, bottom = 5.dp),
    )
}

@Composable
private fun SidebarItem(
    destination: DesktopDestination,
    selected: Boolean,
    onClick: () -> Unit,
) {
    val palette = desktopPalette()
    val reduced = LocalDesktopReducedMotion.current
    val fill by animateColorAsState(if (selected) palette.accent.copy(alpha = .14f) else Color.Transparent,
        tween(if (reduced) 0 else 150), label = "Sidebar selection")
    Row(Modifier.fillMaxWidth().height(31.dp).clip(SideRowShape).background(fill)
        .desktopInteractive(scale = .99f, hoverColor = palette.foreground.copy(alpha = .03f), onClick = onClick)
        .padding(horizontal = 12.dp), verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        DesktopGlyph(destination.icon, palette.accent, 18.dp, selected = selected)
        Text(destination.title, color = palette.foreground, fontSize = 13.sp,
            fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal)
    }
}

@Composable
internal fun SearchField(
    value: String,
    onValueChange: (String) -> Unit,
    modifier: Modifier = Modifier,
    onSubmit: () -> Unit = {},
    placeholder: String = "Search songs, artists, albums, and playlists",
    label: String = "Search music",
    leadingGlyph: DesktopGlyphKind = DesktopGlyphKind.SEARCH,
    compact: Boolean = false,
) {
    val palette = desktopPalette()
    var focused by remember { mutableStateOf(false) }
    androidx.compose.foundation.text.BasicTextField(
        value = value, onValueChange = onValueChange, singleLine = true,
        textStyle = androidx.compose.ui.text.TextStyle(fontFamily = DesktopWebFont, color = palette.foreground, fontSize = 14.sp),
        cursorBrush = androidx.compose.ui.graphics.SolidColor(palette.accent),
        modifier = modifier.then(dev.nucleusframework.macoscompose.components.LocalNoWindowDragModifier.current).onFocusChanged { focused = it.isFocused }
            .height(if (compact) 34.dp else 44.dp)
            .clip(CircleShape)
            .background(palette.foreground.copy(alpha = .065f))
            .border(if (focused) 2.dp else .5.dp, if (focused) palette.accent.copy(alpha = .65f) else palette.separator, CircleShape)
            .onPreviewKeyEvent {
                if (it.key == Key.Enter && it.type == KeyEventType.KeyUp) { onSubmit(); true } else false
            }.semantics { contentDescription = label },
        decorationBox = { input ->
            Row(Modifier.fillMaxSize().padding(horizontal = if (compact) 11.dp else 14.dp),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                DesktopGlyph(leadingGlyph, palette.muted, 16.dp)
                Box(Modifier.weight(1f), contentAlignment = Alignment.CenterStart) {
                    if (value.isEmpty()) Text(placeholder, color = palette.muted, fontSize = 14.sp, maxLines = 1,
                        overflow = TextOverflow.Ellipsis)
                    input()
                }
                if (value.isNotEmpty()) DesktopIconButton(DesktopGlyphKind.REMOVE, "Clear search", controlSize = 22.dp,
                    onClick = { onValueChange("") })
            }
        },
    )
}

@Composable
internal fun DesktopMiniPlayer(
    playback: DesktopCompactPlayback,
    controller: DesktopMusicController,
    backdrop: LayerBackdrop,
    crossfadeEnabled: Boolean,
    onToggleCrossfade: () -> Unit,
    onExpand: () -> Unit,
    sharedElements: PlaybackSharedElements,
    onQueueClick: () -> Unit,
    onLyricsClick: () -> Unit,
    sleepTimerActive: Boolean,
    onSleepTimerClick: () -> Unit,
    appearance: com.convx.music.playback.AppearanceSettings,
    reducedMotion: Boolean,
    liked: Boolean,
    likeEnabled: Boolean,
    onToggleLike: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val palette = desktopPalette()
    val track = playback.track
    BoxWithConstraints(modifier) {
    val compact = maxWidth < 500.dp
    Row(Modifier.fillMaxSize()
        .shadow(14.dp, PlayerShape)
        .clip(PlayerShape)
        .then(if (appearance.glassEnabled) Modifier.desktopGlass(backdrop, PlayerShape, LiquidGlassMaterials.MiniPlayer.copy(
            tint = palette.surface.copy(alpha = appearance.glassOpacity), blurRadius = appearance.glassBlurRadius.dp,
            saturation = appearance.glassSaturation, refractionHeight = 8.dp, refractionAmount = appearance.glassLensAmount.dp,
            chromaticAberration = appearance.glassChromaticAberration, depthEffect = appearance.glassDepthEffect)) else Modifier.background(palette.surface))
        .border(0.5.dp, palette.separator, PlayerShape)
        .semantics { contentDescription = "Mini player" }
        .padding(horizontal = 10.dp, vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            Row(sharedElements.controls, verticalAlignment = Alignment.CenterVertically) {
                if (!compact) DesktopMiniPlayerButton(DesktopGlyphKind.SHUFFLE, if (playback.shuffleEnabled) "Turn shuffle off" else "Turn shuffle on", enabled = track != null, selected = playback.shuffleEnabled, onClick = controller::toggleShuffle)
                DesktopMiniPlayerButton(DesktopGlyphKind.PREVIOUS, "Previous track", enabled = playback.canSkipPrevious, onClick = { controller.requestSkip(false) })
                DesktopMiniPlayerButton(if (playback.isPlaying || playback.playWhenReady) DesktopGlyphKind.PAUSE else DesktopGlyphKind.PLAY,
                     if (playback.isPlaying || playback.playWhenReady) "Pause" else "Play", modifier = sharedElements.playPause,
                     enabled = track != null || playback.mediaItemCount > 0, onClick = controller::togglePlayPause)
                DesktopMiniPlayerButton(DesktopGlyphKind.NEXT, "Next track", enabled = playback.canSkipNext, onClick = { controller.requestSkip(true) })
                if (!compact) DesktopMiniPlayerButton(if (playback.repeatMode == PlaybackRepeatMode.ONE) DesktopGlyphKind.REPEAT_ONE else DesktopGlyphKind.REPEAT,
                    "Repeat: ${playback.repeatMode.name.lowercase()}", enabled = track != null, selected = playback.repeatMode != PlaybackRepeatMode.OFF, onClick = controller::cycleRepeatMode)
            }
            Column(Modifier.weight(1f).padding(horizontal = 4.dp)) {
                Row(Modifier.fillMaxWidth().height(34.dp).desktopInteractive(scale = .995f, enabled = track != null, onClick = onExpand),
                    verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                     DesktopArtwork(track?.artworkUrl, sharedElements.artwork.size(34.dp).clip(RoundedCornerShape(5.dp)))
                    Column(Modifier.weight(1f)) {
                        Text(track?.title ?: "Nothing Playing", modifier = sharedElements.title, fontSize = 12.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                         Text(playback.errorMessage ?: if (playback.phase == PlaybackPhase.BUFFERING && playback.playWhenReady) "Preparing audio…" else track?.artists?.joinToString().orEmpty(),
                            modifier = sharedElements.artist, color = palette.muted, fontSize = 10.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                }
                DesktopPlayerProgress(controller, compact = true, reducedMotion = reducedMotion)
            }
            PushButton(onClick = onToggleLike, enabled = likeEnabled, style = PushButtonStyle.BorderlessBezel,
                modifier = Modifier.size(36.dp).semantics {
                    contentDescription = if (liked) "Remove from Liked Music" else "Add to Liked Music"
                    stateDescription = if (liked) "Liked" else "Not liked"
                }) {
                DesktopGlyph(if (liked) DesktopGlyphKind.FAVORITED else DesktopGlyphKind.FAVORITE,
                    if (liked) palette.accent else palette.foreground, 19.dp)
            }
            DesktopMiniPlayerButton(DesktopGlyphKind.LYRICS, "Lyrics", enabled = track != null, onClick = onLyricsClick)
            DesktopMiniPlayerButton(DesktopGlyphKind.QUEUE, "Queue", modifier = sharedElements.queue, enabled = playback.mediaItemCount > 0, onClick = onQueueClick)
            Box {
                var volumeOpen by remember { mutableStateOf(false) }
                DesktopMiniPlayerButton(DesktopGlyphKind.VOLUME, "Volume", onClick = { volumeOpen = !volumeOpen })
                dev.nucleusframework.macoscompose.components.DropdownMenu(volumeOpen, { volumeOpen = false }) {
                    Box(Modifier.width(180.dp).padding(12.dp)) { DesktopPlayerVolume(controller) }
                }
            }
    }
    }
}

@Composable
private fun DesktopMiniPlayerButton(
    kind: DesktopGlyphKind,
    label: String,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    selected: Boolean = false,
    onClick: () -> Unit,
) {
    val palette = desktopPalette()
    Box(modifier.size(30.dp).clip(CircleShape)
        .semantics { contentDescription = label }
        .desktopInteractive(enabled = enabled, scale = .9f, hoverColor = palette.foreground.copy(alpha = .08f), onClick = onClick),
        contentAlignment = Alignment.Center) {
        DesktopGlyph(kind, (if (selected) palette.accent else palette.foreground).copy(alpha = if (enabled) 1f else .4f),
            if (kind == DesktopGlyphKind.PLAY || kind == DesktopGlyphKind.PAUSE) 21.dp else 16.dp)
    }
}

@Composable
private fun DesktopQueuePanel(
    queue: PlaybackQueueSnapshot,
    controller: PlaybackQueueController,
    onDismiss: () -> Unit,
    backdrop: LayerBackdrop,
    micaBackdropActive: Boolean,
    glass: Boolean,
    modifier: Modifier = Modifier,
) {
    val palette = desktopPalette()
    val menu = LocalDesktopContextMenu.current
    val keys = remember(queue.entries) {
        val occurrences = mutableMapOf<Pair<String, String>, Int>()
        queue.entries.map { entry ->
            val id = entry.providerId to entry.id
            val occurrence = occurrences.getOrDefault(id, 0)
            occurrences[id] = occurrence + 1
            "${entry.providerId}:${entry.id}:$occurrence"
        }
    }
    val listState = rememberLazyListState()
    val reorderState = rememberReorderableLazyListState(listState) { from, to ->
        val fromIndex = keys.indexOf(from.key)
        val toIndex = keys.indexOf(to.key)
        if (fromIndex >= 0 && toIndex >= 0) controller.moveQueueItem(fromIndex, toIndex)
    }
    Column(
        modifier = modifier
            .fillMaxHeight()
            .then(if (glass) Modifier.desktopGlass(backdrop, RoundedCornerShape(0.dp),
                LiquidGlassMaterials.MiniPlayer.copy(tint = palette.surface.copy(alpha = .6f),
                    blurRadius = 16.dp, saturation = 2.2f, refractionAmount = 0.dp)) else Modifier.background(palette.surface))
            .drawBehind { drawLine(palette.separator, Offset.Zero, Offset(0f, size.height), 1.dp.toPx()) }
            .padding(horizontal = 16.dp, vertical = 18.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
                Text("Queue", color = palette.foreground, fontSize = 19.sp, fontWeight = FontWeight.Bold)
                Text(queue.entries.getOrNull(queue.currentIndex)?.let { "From ${it.title}" } ?: "${queue.entries.size} songs", color = palette.muted, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Text("Clear", Modifier.desktopInteractive(enabled = queue.entries.size > queue.currentIndex + 1,
                    onClick = controller::removeQueueItemsAfterCurrent), color = palette.accent, fontSize = 13.sp)
                DesktopIconButton(
                    kind = DesktopGlyphKind.CLOSE,
                    description = "Close queue",
                    onClick = onDismiss,
                )
            }
        }
        if (queue.entries.isEmpty()) {
            Text("Your queue is empty.", color = palette.muted, fontSize = 13.sp, modifier = Modifier.padding(vertical = 22.dp))
        } else {
            LazyColumn(
                state = listState,
                modifier = Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                itemsIndexed(queue.entries, key = { index, _ -> keys[index] }) { index, entry ->
                    val showOptions = {
                        menu.show(listOf(
                            DesktopContextAction("Play") { controller.playQueueItem(index) },
                            DesktopContextAction("Move Up", index > 0) { controller.moveQueueItem(index, index - 1) },
                            DesktopContextAction("Move Down", index < queue.entries.lastIndex) { controller.moveQueueItem(index, index + 1) },
                            DesktopContextAction("Remove from Queue") { controller.removeQueueItem(index) },
                        ))
                    }
                    ReorderableItem(reorderState, key = keys[index]) { dragging ->
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .drawBehind { drawLine(palette.separator, Offset(50.dp.toPx(), size.height), Offset(size.width, size.height), .5.dp.toPx()) }
                            .background(if (index == queue.currentIndex) palette.foreground.copy(alpha = .055f) else Color.Transparent)
                             .desktopInteractive(scale = 1f, hoverColor = palette.foreground.copy(alpha = .03f),
                                 onContextMenu = showOptions) { controller.playQueueItem(index) }
                            .padding(vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Box(Modifier.size(24.dp, 40.dp).draggableHandle()
                            .semantics { contentDescription = "Reorder ${entry.title}" }, contentAlignment = Alignment.Center) {
                            DesktopGlyph(DesktopGlyphKind.SIDEBAR, if (dragging) palette.accent else palette.muted, 15.dp)
                        }
                        Box(Modifier.size(40.dp).clip(RoundedCornerShape(5.dp)).background(palette.foreground.copy(alpha = 0.08f))) {
                             DesktopArtwork(entry.artworkUrl, Modifier.fillMaxSize())
                        }
                        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                            Text(
                                entry.title,
                                color = palette.foreground,
                                fontSize = 13.sp,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                             val subtitle = listOfNotNull("Queued".takeIf { entry.origin == PlaybackQueueOrigin.MANUAL },
                                 entry.artists.joinToString().takeIf { it.isNotBlank() }).joinToString(" · ")
                             Text(subtitle, color = palette.muted, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        }
                         DesktopIconButton(DesktopGlyphKind.MORE, "Queue options for ${entry.title}", controlSize = 26.dp, onClick = showOptions)
                    }
                    }
                }
            }
        }
    }
}

@Composable
internal fun DesktopWindowControlPill(
    onCloseWindow: () -> Unit,
    onMinimizeWindow: () -> Unit,
    onZoomWindow: () -> Unit,
) {
    val palette = desktopPalette()
    Row(Modifier.shadow(5.dp, CircleShape).clip(CircleShape)
        .background(palette.surface.copy(alpha = .8f)).border(.5.dp, palette.separator, CircleShape)
        .padding(horizontal = 7.dp, vertical = 3.dp), verticalAlignment = Alignment.CenterVertically) {
        DesktopIconButton(DesktopGlyphKind.WINDOW_MINIMIZE, "Minimize window", controlSize = 24.dp, glyphSize = 13.dp, onClick = onMinimizeWindow)
        DesktopIconButton(DesktopGlyphKind.WINDOW_ZOOM, "Zoom window", controlSize = 24.dp, glyphSize = 13.dp, onClick = onZoomWindow)
        DesktopIconButton(DesktopGlyphKind.WINDOW_CLOSE, "Close window", controlSize = 24.dp, glyphSize = 13.dp, onClick = onCloseWindow)
    }
}

@Composable
private fun DesktopIconButton(
    kind: DesktopGlyphKind,
    description: String,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    selected: Boolean = false,
    prominent: Boolean = false,
    clipContent: Boolean = true,
    controlSize: Dp = 35.dp,
    glyphSize: Dp = 17.dp,
    onClick: () -> Unit,
) {
    val palette = desktopPalette()
    Box(modifier.size(controlSize).clip(CircleShape)
        .background(if (selected || prominent) palette.foreground.copy(alpha = .1f) else Color.Transparent)
        .semantics { contentDescription = description }
        .desktopInteractive(enabled = enabled, scale = .9f, hoverColor = palette.foreground.copy(alpha = .08f), onClick = onClick),
        contentAlignment = Alignment.Center) {
        DesktopGlyph(kind, (if (selected) palette.accent else palette.foreground).copy(alpha = if (enabled) 1f else .3f), glyphSize)
    }
}

internal enum class DesktopGlyphKind(val symbolName: String) {
    FOLDER("folder"),
    DOWNLOAD("arrow.down.circle"),
    VOLUME("speaker.wave.2.fill"),
    MUTE("speaker.slash.fill"),
    COLLAPSE("chevron.down"),
    AUTOMIX("sparkles"),
    EQUALIZER("slider.horizontal.3"),
    INFO("info.circle"),
    FAVORITE("star"),
    FAVORITED("star.fill"),
    APPEARANCE("circle.lefthalf.filled"),
    SETTINGS("gearshape"),
    HOUSE("house"),
    SEARCH("magnifyingglass"),
    GRID("square.grid.2x2"),
    MUSIC_NOTE("music.note"),
    CHARTS("chart.bar.fill"),
    RADIO("dot.radiowaves.left.and.right"),
    LIBRARY("music.note.square.stack.fill"),
    PLAYLIST("music.note.list"),
    ALBUM("square.stack"),
    ARTIST("mic"),
    PROFILE("person.crop.circle"),
    FILTER("line.3.horizontal.decrease"),
    SIDEBAR("line.3.horizontal"),
    SHUFFLE("shuffle"),
    REPEAT_ONE("repeat.1"),
    PREVIOUS("backward.fill"),
    PLAY("play.fill"),
    PAUSE("pause.fill"),
    NEXT("forward.fill"),
    REPEAT("repeat"),
    CROSSFADE("arrow.left.arrow.right"),
    QUEUE("list.bullet"),
    MOVE_UP("arrow.up"),
    MOVE_DOWN("arrow.down"),
    REMOVE("xmark"),
    CLEAR_UP_NEXT("text.badge.minus"),
    CLOSE("xmark.circle.fill"),
    LYRICS("quote.bubble"),
    TIMER("moon.fill"),
    MORE("ellipsis"),
    HISTORY("clock.arrow.circlepath"),
    SAVE("plus"),
    SAVED("checkmark"),
    ADD_TO_PLAYLIST("text.badge.plus"),
    BACK("chevron.left"),
    FORWARD("chevron.right"),
    RELOAD("arrow.clockwise"),
    MINIMIZE("minus"),
    MAXIMIZE("square"),
    WINDOW_MINIMIZE("minus"),
    WINDOW_ZOOM("arrow.up.left.and.arrow.down.right"),
    WINDOW_CLOSE("xmark");
}

@Composable
internal fun DesktopGlyph(kind: DesktopGlyphKind, color: Color, size: Dp, selected: Boolean = false) {
    val symbol = remember(kind, selected) {
        val filled = if (selected) when (kind) {
            DesktopGlyphKind.HOUSE, DesktopGlyphKind.GRID, DesktopGlyphKind.FOLDER, DesktopGlyphKind.ALBUM,
            DesktopGlyphKind.ARTIST, DesktopGlyphKind.PROFILE, DesktopGlyphKind.SETTINGS, DesktopGlyphKind.LYRICS,
            DesktopGlyphKind.DOWNLOAD -> SfSymbol.named("${kind.symbolName}.fill")
            else -> null
        } else null
        filled ?: SfSymbol.named(kind.symbolName) ?: error("Unknown SF Symbol: ${kind.symbolName}")
    }
    SfSymbolIcon(
        symbol = symbol,
        modifier = Modifier.size(size),
        size = size,
        weight = SfWeight.Bold,
        mode = SfRenderingMode.Monochrome,
        tint = desktopAccentForeground(color, icon = true),
        contentDescription = null,
    )
}

@Composable
internal fun Text(
    text: String,
    modifier: Modifier = Modifier,
    color: Color = DesktopForeground,
    fontSize: TextUnit = 14.sp,
    fontWeight: FontWeight? = null,
    letterSpacing: TextUnit = TextUnit.Unspecified,
    lineHeight: TextUnit = TextUnit.Unspecified,
    maxLines: Int = Int.MAX_VALUE,
    overflow: TextOverflow = TextOverflow.Clip,
    textAlign: androidx.compose.ui.text.style.TextAlign? = null,
) {
    ComposeText(
        text = text,
        modifier = modifier,
        style = TextStyle(fontFamily = DesktopWebFont, color = desktopAccentForeground(color), fontSize = fontSize, fontWeight = fontWeight, letterSpacing = letterSpacing, lineHeight = lineHeight, textAlign = textAlign ?: androidx.compose.ui.text.style.TextAlign.Unspecified),
        maxLines = maxLines,
        overflow = overflow,
    )
}

private fun formatTime(milliseconds: Long): String {
    val totalSeconds = milliseconds.coerceAtLeast(0L) / 1_000L
    return "${totalSeconds / 60}:${(totalSeconds % 60).toString().padStart(2, '0')}"
}
