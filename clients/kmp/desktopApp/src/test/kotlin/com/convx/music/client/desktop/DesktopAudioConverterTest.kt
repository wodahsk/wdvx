package com.convx.music.client.desktop

import com.convx.music.playback.PcmFormat
import com.convx.music.playback.PcmSamples
import kotlinx.coroutines.runBlocking
import org.bytedeco.ffmpeg.global.avcodec.AV_CODEC_ID_AAC
import org.bytedeco.ffmpeg.global.avcodec.AV_CODEC_ID_FLAC
import org.bytedeco.ffmpeg.global.avcodec.AV_CODEC_ID_MP3
import org.bytedeco.ffmpeg.global.avcodec.AV_CODEC_ID_PCM_S24LE
import org.bytedeco.javacv.FFmpegFrameGrabber
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.ByteArrayInputStream
import java.io.File
import java.io.IOException
import java.nio.file.FileAlreadyExistsException
import javax.sound.sampled.AudioFileFormat
import javax.sound.sampled.AudioInputStream
import javax.sound.sampled.AudioSystem
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue

class DesktopAudioConverterTest {
    @get:Rule val temporary = TemporaryFolder()

    @Test
    fun convertsHighResolutionAudioToEveryOfferedFormat() = runBlocking {
        val source = sourceWav()
        val original = source.readBytes()
        val codecs = mapOf(
            DesktopAudioFormat.MP3 to AV_CODEC_ID_MP3,
            DesktopAudioFormat.WAV to AV_CODEC_ID_PCM_S24LE,
            DesktopAudioFormat.FLAC to AV_CODEC_ID_FLAC,
            DesktopAudioFormat.M4A to AV_CODEC_ID_AAC,
        )
        for ((format, codec) in codecs) {
            val output = temporary.root.resolve("output.${format.extension}")
            assertEquals(output.toPath(), convertAudioFile(source.toPath(), output.toPath(), format))
            FFmpegFrameGrabber(output).use { reader ->
                reader.start()
                assertEquals(codec, reader.audioCodec, format.label)
                assertEquals(1, reader.audioChannels)
                var decodedSamples = 0
                while (true) {
                    val frame = reader.grabSamples() ?: break
                    decodedSamples += frame.samples[0].remaining()
                }
                assertTrue(decodedSamples.toDouble() / reader.sampleRate >= 0.115, "${format.label} trimmed the source audio")
            }
        }
        assertContentEquals(original, source.readBytes())
    }

    @Test
    fun refusesToReplaceAnExistingFile() = runBlocking {
        val source = sourceWav()
        val output = temporary.newFile("existing.mp3").apply { writeText("existing contents") }

        assertFailsWith<FileAlreadyExistsException> {
            convertAudioFile(source.toPath(), output.toPath(), DesktopAudioFormat.MP3)
        }
        assertEquals("existing contents", output.readText())
        assertEquals(setOf(source.name, output.name), temporary.root.list()!!.toSet())
    }

    @Test
    fun doesNotLeaveOutputWhenDecodingFails() = runBlocking {
        val source = temporary.newFile("invalid.wav").apply { writeText("not audio") }
        val output = temporary.root.resolve("output.m4a")

        assertFailsWith<IOException> {
            convertAudioFile(source.toPath(), output.toPath(), DesktopAudioFormat.M4A)
        }
        assertEquals(setOf(source.name), temporary.root.list()!!.toSet())
    }

    @Test
    fun batchKeepsExistingFilesAndContinuesAfterAnInvalidInput() = runBlocking {
        val first = sourceWav()
        val second = first.copyTo(temporary.newFolder("second").resolve(first.name))
        val invalid = temporary.newFile("invalid.wav").apply { writeText("not audio") }
        val folder = temporary.newFolder("output")
        val existing = folder.resolve("original sample.flac").apply { writeText("keep this file") }
        val progress = mutableListOf<Int>()

        val failed = convertAudioBatch(listOf(first, invalid, second), folder, DesktopAudioFormat.FLAC) { progress += it }

        assertEquals(listOf(invalid.name), failed)
        assertEquals(listOf(1, 2, 3), progress)
        assertEquals("keep this file", existing.readText())
        val copies = listOf("original sample (2).flac", "original sample (3).flac")
        assertEquals((copies + existing.name).toSet(), folder.list()!!.toSet())
        for (name in copies) {
            FFmpegFrameGrabber(folder.resolve(name)).use {
                it.start()
                assertEquals(AV_CODEC_ID_FLAC, it.audioCodec)
            }
        }
    }

    private fun sourceWav(): File {
        val format = PcmFormat(96_000, 1, 24)
        val frames = 12_000
        val data = ByteArray(frames * format.frameSize)
        repeat(frames) { index ->
            PcmSamples.write(data, index * format.frameSize, kotlin.math.sin(index / 20.0) * 0.25, format)
        }
        return temporary.newFile("original sample.wav").also { file ->
            AudioInputStream(ByteArrayInputStream(data), format.javaFormat(), frames.toLong()).use {
                AudioSystem.write(it, AudioFileFormat.Type.WAVE, file)
            }
        }
    }
}
