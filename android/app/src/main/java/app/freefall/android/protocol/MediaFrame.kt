package app.freefall.android.protocol

import java.nio.ByteBuffer
import java.nio.ByteOrder

/**
 * 13-byte big-endian `>BdI` binary media frame codec matching the Freefall protocol:
 * - byte   0: frame type ([SCREEN_FRAME]=1, [AUDIO_IN]=2, [VOICE_OUT]=3)
 * - bytes 1..8: IEEE 754 big-endian double timestamp (seconds)
 * - bytes 9..12: unsigned 32-bit big-endian payload byte length
 * - bytes 13..: raw payload bytes
 */
data class MediaFrame(
    val type: Byte,
    val timestamp: Double,
    val payload: ByteArray,
) {
    init {
        require(isValidType(type)) { "Invalid MediaFrame type: $type" }
        require(timestamp.isFinite()) { "MediaFrame timestamp must be finite." }
        require(payload.size <= MAX_PAYLOAD_BYTES) {
            "MediaFrame payload exceeds max size ($MAX_PAYLOAD_BYTES bytes): ${payload.size}"
        }
    }

    fun encode(): ByteArray {
        val buffer = ByteBuffer.allocate(HEADER_SIZE + payload.size).order(ByteOrder.BIG_ENDIAN)
        buffer.put(type)
        buffer.putDouble(timestamp)
        buffer.putInt(payload.size)
        buffer.put(payload)
        return buffer.array()
    }

    override fun equals(other: Any?): Boolean {
        if (this === other) return true
        if (other !is MediaFrame) return false
        return type == other.type &&
            timestamp.compareTo(other.timestamp) == 0 &&
            payload.contentEquals(other.payload)
    }

    override fun hashCode(): Int {
        var result = type.toInt()
        result = 31 * result + timestamp.hashCode()
        result = 31 * result + payload.contentHashCode()
        return result
    }

    companion object {
        const val HEADER_SIZE: Int = 13
        const val SCREEN_FRAME: Byte = 1
        const val AUDIO_IN: Byte = 2
        const val VOICE_OUT: Byte = 3
        const val MAX_PAYLOAD_BYTES: Int = 16 * 1024 * 1024

        fun isValidType(type: Byte): Boolean =
            type == SCREEN_FRAME || type == AUDIO_IN || type == VOICE_OUT

        fun decode(bytes: ByteArray): MediaFrame {
            require(bytes.size >= HEADER_SIZE) {
                "MediaFrame buffer too short: ${bytes.size} bytes (expected >= $HEADER_SIZE)."
            }
            val buffer = ByteBuffer.wrap(bytes).order(ByteOrder.BIG_ENDIAN)
            val type = buffer.get()
            require(isValidType(type)) { "Unknown MediaFrame type: $type" }

            val timestamp = buffer.getDouble()
            require(timestamp.isFinite()) { "MediaFrame timestamp must be finite." }

            val lengthUnsigned = buffer.getInt().toLong() and 0xFFFF_FFFFL
            require(lengthUnsigned <= MAX_PAYLOAD_BYTES.toLong()) {
                "MediaFrame length exceeds max allowed ($MAX_PAYLOAD_BYTES): $lengthUnsigned"
            }
            val length = lengthUnsigned.toInt()
            val remaining = bytes.size - HEADER_SIZE
            require(remaining == length) {
                "MediaFrame payload length mismatch: header=$length actual=$remaining"
            }

            val payload = ByteArray(length)
            if (length > 0) {
                buffer.get(payload)
            }
            return MediaFrame(type = type, timestamp = timestamp, payload = payload)
        }
    }
}
