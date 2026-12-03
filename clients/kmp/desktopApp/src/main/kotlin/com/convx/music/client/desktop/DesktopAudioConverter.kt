package com.convx.music.client.desktop

import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.runInterruptible
import kotlinx.coroutines.withContext
import org.bytedeco.ffmpeg.ffmpeg as FFmpegExecutable
import org.bytedeco.javacpp.Loader
import java.io.File
import java.io.IOException
import java.nio.file.FileAlreadyExistsException
import java.nio.file.Files
import java.nio.file.LinkOption
import java.nio.file.Path

internal enum class DesktopAudioFormat(val encoder: String) {
    MP3("libmp3lame"),
    WAV("pcm_s24le"),
    FLAC("flac"),
    M4A("aac");

    val extension: String get() = name.lowercase()
    val label: String get() = if (this == M4A) "M4A (AAC)" else name

    fun outputName(source: File): String {
        val suffix = if (source.extension.equals(extension, true)) "-converted" else ""
        return "${source.nameWithoutExtension}$suffix.$extension"
    }
}

internal suspend fun convertAudioFile(source: Path, destination: Path, format: DesktopAudioFormat): Path =
    withContext(Dispatchers.IO) {
        require(Files.isRegularFile(source) && Files.isReadable(source)) { "Choose a readable audio file." }
        val output = destination.toAbsolutePath().normalize()
        if (Files.exists(output, LinkOption.NOFOLLOW_LINKS)) {
            throw FileAlreadyExistsException(output.toString())
        }

        // Stage beside the destination so failed or canceled conversions never publish a partial file.
        val temporary = Files.createTempFile(output.parent, ".convx-audio-", ".${format.extension}")
        try {
            val options = when (format) {
                DesktopAudioFormat.MP3, DesktopAudioFormat.M4A -> listOf("-b:a", "192k")
                DesktopAudioFormat.FLAC -> listOf("-sample_fmt", "s32")
                DesktopAudioFormat.WAV -> emptyList()
            }
            val command = listOf(
                Loader.load(FFmpegExecutable::class.java), "-nostdin", "-hide_banner", "-loglevel", "error",
                "-xerror", "-abort_on", "empty_output", "-protocol_whitelist", "file",
                "-i", source.toAbsolutePath().toString(), "-map", "0:a:0", "-c:a", format.encoder,
            ) + options + listOf("-y", temporary.toString())
            val exitCode = runInterruptible {
                val process = ProcessBuilder(command)
                    .redirectOutput(ProcessBuilder.Redirect.DISCARD)
                    .redirectError(ProcessBuilder.Redirect.DISCARD)
                    .start()
                try {
                    process.waitFor()
                } finally {
                    if (process.isAlive) process.destroyForcibly().waitFor()
                }
            }
            if (exitCode != 0) {
                throw IOException("Check that the input contains readable audio and the destination has free space.")
            }
            ensureActive()
            Files.move(temporary, output)
        } finally {
            Files.deleteIfExists(temporary)
        }
    }

internal suspend fun convertAudioBatch(
    sources: List<File>,
    folder: File,
    format: DesktopAudioFormat,
    onFileStarted: (Int) -> Unit,
): List<String> {
    val failed = mutableListOf<String>()
    sources.forEachIndexed { index, source ->
        onFileStarted(index + 1)
        val output = folder.resolve(format.outputName(source))
        try {
            var destination = output
            var copyNumber = 2
            while (true) {
                try {
                    convertAudioFile(source.toPath(), destination.toPath(), format)
                    break
                } catch (_: FileAlreadyExistsException) {
                    destination = folder.resolve("${output.nameWithoutExtension} (${copyNumber++}).${format.extension}")
                }
            }
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            failed += source.name
        }
    }
    return failed
}
