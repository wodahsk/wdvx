package com.convx.music.client.desktop

import com.convx.music.playback.*
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.ByteArrayInputStream
import java.io.IOException
import javax.sound.sampled.*
import kotlin.test.*

class DesktopAudioPrecisionTest {
    @get:Rule val temporary = TemporaryFolder()

    @Test fun fillsTheOutputBeforeStartingOrResumingAfterASeek() = runBlocking {
        val format = PcmFormat(48_000, 2, 16)
        val source = temporary.newFile("preroll.wav")
        val frames = format.sampleRate * 2
        AudioInputStream(ByteArrayInputStream(ByteArray(frames * format.frameSize)), format.javaFormat(), frames.toLong())
            .use { AudioSystem.write(it, AudioFileFormat.Type.WAVE, source) }
        val starts = Channel<Int>(Channel.UNLIMITED)
        val closed = CompletableDeferred<Unit>()
        val capacity = format.sampleRate / 10
        val player = DesktopStreamPlayer(
            onReady = { _, _ -> }, onProgress = { _, _, _ -> }, onStalled = {}, onPlaying = {}, onEnded = {},
            onError = { _, message -> starts.close(IOException(message)) },
            openOutput = { inputFormat, _ -> object : DesktopPcmOutput {
                override val format = inputFormat
                override val description = PlaybackAudioOutput(format, format, PlaybackAudioOutputMode.SYSTEM_MIXER,
                    "Test device", processingApplied = false)
                override var queuedFrames = 0
                    private set
                override val playedFrames = 0L
                override fun write(bytes: ByteArray, offset: Int, length: Int): Int {
                    val added = minOf(capacity - queuedFrames, length / format.frameSize)
                    queuedFrames += added
                    return added * format.frameSize
                }
                override fun start() { starts.trySend(queuedFrames) }
                override fun pause() = Unit
                override fun flush() { queuedFrames = 0 }
                override fun close() = Unit
            } },
        )
        try {
            player.play("fixture", source.toURI().toString()) { true }
            assertEquals(capacity, withTimeout(5_000) { starts.receive() })
            player.seekTo(500)
            assertEquals(capacity, withTimeout(5_000) { starts.receive() })
        } finally {
            player.close { closed.complete(Unit) }
            withTimeout(5_000) { closed.await() }
            starts.cancel()
        }
    }

    @Test fun decodingRetainsHighResolutionPcmAndQuietSamples() = runBlocking {
        val formats = listOf(PcmFormat(96_000, 2, 24), PcmFormat(192_000, 2, 32), PcmFormat(48_000, 2, 32, PcmEncoding.FLOAT))
        for (format in formats) {
            val source = temporary.newFile("precision-${format.bitsPerSample}-${format.encoding}.wav")
            val samples = listOf(-.75, 1.0 / 8_388_608, -.000001, .5)
            val data = ByteArray(4_800 * format.frameSize)
            repeat(4_800 * format.channels) { index -> PcmSamples.write(data, index * format.bytesPerSample, samples[index % samples.size], format) }
            AudioInputStream(ByteArrayInputStream(data), format.javaFormat(), 4_800).use { AudioSystem.write(it, AudioFileFormat.Type.WAVE, source) }
            val decoder = DesktopAudioTranscoder()
            try {
                val decoded = decoder.transcode(source.path)
                AudioSystem.getAudioInputStream(decoded.toFile()).use { input ->
                    val result = input.format.pcmFormat()
                    assertEquals(format.sampleRate, result.sampleRate)
                    assertEquals(format.channels, result.channels)
                    assertEquals(format.bitsPerSample, result.bitsPerSample)
                    assertEquals(format.encoding, result.encoding)
                    assertContentEquals(data, input.readAllBytes(), "Decoded samples changed for $format")
                }
            } finally { decoder.close() }
        }
    }

    @Test fun lossyStreamsStayAtSixteenBit() = runBlocking {
        val source = temporary.newFile("lossy.m4a")
        val recorder = org.bytedeco.javacv.FFmpegFrameRecorder(source, 2).apply {
            format = "mp4"; audioCodecName = "aac"; sampleRate = 44_100; audioBitrate = 128_000
        }
        recorder.start()
        val tone = ShortArray(44_100 * 2) { (kotlin.math.sin(it / 20.0) * 8_000).toInt().toShort() }
        recorder.recordSamples(44_100, 2, java.nio.ShortBuffer.wrap(tone))
        recorder.stop(); recorder.release()
        val decoder = DesktopAudioTranscoder()
        try {
            AudioSystem.getAudioInputStream(decoder.transcode(source.path).toFile()).use { input ->
                assertEquals(16, input.format.sampleSizeInBits)
                assertEquals(AudioFormat.Encoding.PCM_SIGNED, input.format.encoding)
            }
        } finally { decoder.close() }
    }
}
