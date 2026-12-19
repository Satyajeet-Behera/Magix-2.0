package app.freefall.android.protocol

import org.junit.Assert.assertEquals
import org.junit.Test
import java.nio.ByteBuffer
import java.nio.ByteOrder

class MediaFrameTest {

    @Test
    fun encodesAndDecodesBigEndian13ByteHeader() {
        val payload = byteArrayOf(10, 20, 30, 40, 50)
        val original = MediaFrame(
            type = MediaFrame.SCREEN_FRAME,
            timestamp = 1700000000.25,
            payload = payload,
        )

        val encoded = original.encode()
        assertEquals(MediaFrame.HEADER_SIZE + payload.size, encoded.size)

        val header = ByteBuffer.wrap(encoded, 0, MediaFrame.HEADER_SIZE).order(ByteOrder.BIG_ENDIAN)
        assertEquals(MediaFrame.SCREEN_FRAME, header.get())
        assertEquals(1700000000.25, header.getDouble(), 0.0)
        assertEquals(payload.size, header.getInt())

        val decoded = MediaFrame.decode(encoded)
        assertEquals(original, decoded)
    }

    @Test
    fun supportsAudioInAndVoiceOutEmptyPayload() {
        val audio = MediaFrame(MediaFrame.AUDIO_IN, 1.5, ByteArray(0))
        val voice = MediaFrame(MediaFrame.VOICE_OUT, 2.75, byteArrayOf(1, 2))

        assertEquals(audio, MediaFrame.decode(audio.encode()))
        assertEquals(voice, MediaFrame.decode(voice.encode()))
    }

    @Test(expected = IllegalArgumentException::class)
    fun rejectsTruncatedHeader() {
        MediaFrame.decode(ByteArray(12))
    }

    @Test(expected = IllegalArgumentException::class)
    fun rejectsUnknownFrameType() {
        val buffer = ByteBuffer.allocate(MediaFrame.HEADER_SIZE).order(ByteOrder.BIG_ENDIAN)
        buffer.put(99.toByte())
        buffer.putDouble(1.0)
        buffer.putInt(0)
        MediaFrame.decode(buffer.array())
    }

    @Test(expected = IllegalArgumentException::class)
    fun rejectsPayloadLengthMismatch() {
        val buffer = ByteBuffer.allocate(MediaFrame.HEADER_SIZE + 2).order(ByteOrder.BIG_ENDIAN)
        buffer.put(MediaFrame.SCREEN_FRAME)
        buffer.putDouble(1.0)
        buffer.putInt(5)
        buffer.put(byteArrayOf(1, 2))
        MediaFrame.decode(buffer.array())
    }
}
