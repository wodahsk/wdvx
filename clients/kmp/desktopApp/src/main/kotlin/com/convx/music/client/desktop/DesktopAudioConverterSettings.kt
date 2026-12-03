package com.convx.music.client.desktop

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.nucleusframework.macoscompose.components.SegmentedControl
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.swing.Swing
import kotlinx.coroutines.withContext
import java.io.File
import java.nio.file.FileAlreadyExistsException

@Composable
internal fun DesktopAudioConverterSettings() {
    val scope = rememberCoroutineScope()
    var sources by remember { mutableStateOf(emptyList<File>()) }
    var format by remember { mutableStateOf(DesktopAudioFormat.MP3) }
    var action by remember { mutableStateOf<Job?>(null) }
    var converting by remember { mutableStateOf(false) }
    var message by remember { mutableStateOf<String?>(null) }

    fun launchAction(block: suspend () -> Unit) {
        if (action != null) return
        action = scope.launch {
            try {
                block()
            } catch (cancelled: CancellationException) {
                if (converting) message = "Conversion canceled. Finished files are kept."
                throw cancelled
            } catch (_: FileAlreadyExistsException) {
                message = "A file already exists at that location. Choose a different name."
            } catch (failure: Exception) {
                message = "Couldn't convert the file. ${failure.message.orEmpty()}"
            } finally {
                converting = false
                action = null
            }
        }
    }

    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Text("Convert local audio files and save new copies.", color = DesktopMuted, fontSize = 13.sp)
        Text(when (sources.size) {
            0 -> "No audio files selected"
            1 -> sources.single().name
            else -> "${sources.size} audio files selected"
        })
        MediaButton("Choose audio files", enabled = action == null) {
            launchAction {
                val selected = withContext(Dispatchers.Swing) { showAudioFilesDialog() }
                if (selected.isNotEmpty()) {
                    sources = selected
                    message = null
                }
            }
        }
        Text("Output format")
        SegmentedControl(
            options = DesktopAudioFormat.entries.map { it.label },
            selectedIndex = format.ordinal,
            onSelectedIndexChange = { index ->
                format = DesktopAudioFormat.entries[index]
                message = null
            },
            enabled = action == null,
        )
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            MediaButton("Convert and save", enabled = sources.isNotEmpty() && action == null, filled = true) {
                val inputs = sources
                val outputFormat = format
                launchAction {
                    if (inputs.size == 1) {
                        val input = inputs.single()
                        val suggested = File(input.parentFile, outputFormat.outputName(input))
                        val selected = withContext(Dispatchers.Swing) {
                            showMediaFileDialog("Save converted audio", listOf(outputFormat.extension), suggested)
                        } ?: return@launchAction
                        val output = if (selected.extension.equals(outputFormat.extension, true)) selected
                        else File("${selected.absolutePath}.${outputFormat.extension}")
                        converting = true
                        message = "Converting…"
                        val saved = convertAudioFile(input.toPath(), output.toPath(), outputFormat)
                        message = "Saved to $saved"
                    } else {
                        val folder = withContext(Dispatchers.Swing) {
                            showMediaFolderDialog("Choose output folder", inputs.first().parentFile)
                        } ?: return@launchAction
                        converting = true
                        val failed = convertAudioBatch(inputs, folder, outputFormat) { current ->
                            message = "Converting file $current of ${inputs.size}…"
                        }
                        val summary = "Saved ${inputs.size - failed.size} of ${inputs.size} files to ${folder.absolutePath}."
                        message = if (failed.isEmpty()) summary
                        else "$summary Failed files: ${failed.take(3).joinToString()}${if (failed.size > 3) ", …" else "."}"
                    }
                }
            }
            if (converting) MediaButton("Cancel") { action?.cancel() }
        }
        message?.let {
            Text(it, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, fontSize = 13.sp)
        }
    }
}
