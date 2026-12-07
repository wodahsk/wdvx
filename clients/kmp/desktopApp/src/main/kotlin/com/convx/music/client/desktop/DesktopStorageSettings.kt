package com.convx.music.client.desktop

import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.koin.compose.koinInject

@Composable
internal fun DesktopStorageSettings() {
    val library: DesktopMediaLibrary = koinInject()
    val media by library.state.collectAsState()
    Column(verticalArrangement = Arrangement.spacedBy(18.dp)) {
        Text("Music and storage", fontSize = 23.sp, fontWeight = FontWeight.Bold)
        Text("${media.index.tracks.size} songs · ${media.index.tracks.sumOf { it.bytes } / (1024 * 1024)} MB", color = DesktopMuted, fontSize = 13.sp)
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            MediaButton("Add music folder") { chooseMediaFolder(library::addFolder) }
            MediaButton("Rescan", enabled = !media.scanning, onClick = library::rescan)
        }
        if (media.scanning) Text("Scanning ${media.scannedFiles} / ${media.totalFiles}", color = DesktopMuted, fontSize = 13.sp)
        media.index.folders.forEach { folder -> Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Text(folder, Modifier.weight(1f), fontSize = 13.sp)
            MediaButton("Remove") { library.removeFolder(folder) }
        } }
        media.message?.let { Text(it, color = DesktopMuted, fontSize = 13.sp) }
    }
}
