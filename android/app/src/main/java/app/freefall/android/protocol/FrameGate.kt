package app.freefall.android.protocol

import kotlin.math.abs

/**
 * Lightweight byte/luma delta gate that skips duplicate or near-identical frames.
 *
 * Keeps a compact sampled snapshot of the last accepted frame so comparisons remain fast
 * and low-memory on mobile devices while still detecting gradual screen drift.
 */
class FrameGate(
    private val changeThreshold: Double = DEFAULT_CHANGE_THRESHOLD,
    private val sampleStride: Int = DEFAULT_SAMPLE_STRIDE,
) {
    init {
        require(changeThreshold in 0.0..1.0) { "changeThreshold must be within [0.0, 1.0]." }
        require(sampleStride >= 1) { "sampleStride must be >= 1." }
    }

    private var lastLength: Int = -1
    private var lastSamples: ByteArray? = null

    @Synchronized
    fun shouldSend(frame: ByteArray): Boolean {
        val currentSamples = sample(frame)
        val prev = lastSamples
        if (prev == null || frame.size != lastLength || currentSamples.size != prev.size) {
            lastLength = frame.size
            lastSamples = currentSamples
            return true
        }
        if (currentSamples.isEmpty()) {
            return false
        }

        var totalDelta = 0L
        for (i in currentSamples.indices) {
            val a = currentSamples[i].toInt() and 0xFF
            val b = prev[i].toInt() and 0xFF
            totalDelta += abs(a - b)
        }
        val normalizedDelta = totalDelta.toDouble() / (currentSamples.size.toDouble() * 255.0)
        return if (normalizedDelta >= changeThreshold) {
            lastLength = frame.size
            lastSamples = currentSamples
            true
        } else {
            false
        }
    }

    fun shouldSendLuma(luma: ByteArray): Boolean = shouldSend(luma)

    @Synchronized
    fun reset() {
        lastLength = -1
        lastSamples = null
    }

    private fun sample(bytes: ByteArray): ByteArray {
        if (bytes.isEmpty()) return ByteArray(0)
        if (sampleStride == 1 || bytes.size <= sampleStride) {
            return bytes.copyOf()
        }
        val count = (bytes.size + sampleStride - 1) / sampleStride
        val out = ByteArray(count)
        var outIndex = 0
        var i = 0
        while (i < bytes.size) {
            out[outIndex++] = bytes[i]
            i += sampleStride
        }
        return out
    }

    companion object {
        const val DEFAULT_CHANGE_THRESHOLD = 0.01
        const val DEFAULT_SAMPLE_STRIDE = 64
    }
}
