package com.convx.music.client.desktop

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.convx.music.playback.presentation.PlaybackSettingsStateHolder
import dev.nucleusframework.macoscompose.components.TextField
import dev.nucleusframework.media.control.MediaControlService
import org.koin.compose.koinInject

@Composable
internal fun DesktopLastFmSettings(settings: PlaybackSettingsStateHolder) {
    val lastFm: DesktopLastFm = koinInject()
    val state by lastFm.state.collectAsState()
    val playbackSettings by settings.state.collectAsState()
    val sharing = playbackSettings.desktopMediaSharingEnabled
    val sharingAvailable = remember { MediaControlService.isAvailable() }
    val uriHandler = LocalUriHandler.current
    var key by remember { mutableStateOf("") }
    var secret by remember { mutableStateOf("") }
    var browserError by remember { mutableStateOf(false) }

    fun openWebsite(url: String) {
        browserError = try {
            uriHandler.openUri(url)
            false
        } catch (_: Exception) {
            true
        }
    }

    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Text("Share the title and artist of tracks you play with Last.fm. Tracks need an artist and title.", color = DesktopMuted)
        when {
            state.username != null -> {
                Text(if (state.expired) "Authorization expired for ${state.username}." else "Connected as ${state.username}")
                MediaButton("Disconnect", enabled = !state.busy, onClick = lastFm::disconnect)
                Text("Disconnect here before using an external scrobbler.", color = DesktopMuted)
            }
            state.awaitingApproval -> {
                Text("Approve access on Last.fm in your browser, then finish connecting here.")
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    MediaButton("Finish connection", enabled = !state.busy, filled = true, onClick = lastFm::finish)
                    MediaButton("Open approval page", enabled = !state.busy) { lastFm.reopenApproval(uriHandler::openUri) }
                    MediaButton("Cancel", enabled = !state.busy, onClick = lastFm::cancelApproval)
                }
            }
            else -> {
                if (sharingAvailable || sharing) {
                    Text("Automatic scrobbling with Pano Scrobbler")
                    Text("Connect Last.fm in Pano once. When sharing is on, $DESKTOP_APP_NAME publishes the track title, artist, and playback status to the system so Pano can detect your plays.", color = DesktopMuted)
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        MediaButton("Get Pano Scrobbler") { openWebsite("https://kawaiidango.github.io/pano-scrobbler/") }
                        MediaButton(
                            if (sharing) "Stop sharing playback" else "Share playback with Pano",
                            enabled = !state.busy && (sharing || sharingAvailable),
                            filled = !sharing,
                        ) {
                            secret = ""
                            settings.setDesktopMediaSharing(!sharing)
                        }
                    }
                }
                if (sharing && sharingAvailable) {
                    Text("Play a song with a title and artist, then enable $DESKTOP_APP_NAME in Pano’s app list.", color = DesktopMuted)
                } else if (sharing) {
                    Text("System playback sharing is unavailable on this device.", color = DesktopMuted)
                } else {
                    Text("Direct Last.fm connection (optional)")
                    Text("This method requires your own Last.fm API key and shared secret.", color = DesktopMuted)
                    MediaButton("Create API credentials", enabled = !state.busy) {
                        openWebsite("https://www.last.fm/api/account/create")
                    }
                    TextField(
                        key, { key = it }, modifier = Modifier.widthIn(max = 420.dp), enabled = !state.busy,
                        label = { Text("API key") }, singleLine = true,
                    )
                    TextField(
                        secret, { secret = it }, modifier = Modifier.widthIn(max = 420.dp), enabled = !state.busy,
                        label = { Text("Shared secret") }, singleLine = true,
                        visualTransformation = PasswordVisualTransformation(),
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password),
                    )
                    MediaButton("Connect Last.fm", enabled = !state.busy && key.isNotBlank() && secret.isNotBlank(), filled = true) {
                        browserError = false
                        lastFm.begin(key, secret, uriHandler::openUri)
                        secret = ""
                    }
                }
            }
        }
        val status = when {
            state.busy -> "Working…"
            browserError -> "Could not open the website."
            else -> state.message
        }
        status?.let { Text(it, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, fontSize = 13.sp) }
    }
}
