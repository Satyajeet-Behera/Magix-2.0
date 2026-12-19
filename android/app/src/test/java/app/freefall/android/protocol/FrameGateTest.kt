package app.freefall.android.protocol

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class FrameGateTest {

    @Test
    fun acceptsFirstFrameSkipsDuplicateAndAcceptsChangedFrame() {
        val gate = FrameGate(changeThreshold = 0.02, sampleStride = 1)
        val frameA = ByteArray(100) { 10 }
        val frameADuplicate = frameA.copyOf()
        val frameB = ByteArray(100) { 200.toByte() }

        assertTrue(gate.shouldSend(frameA))
        assertFalse(gate.shouldSend(frameADuplicate))
        assertTrue(gate.shouldSend(frameB))
    }

    @Test
    fun ignoresSmallNoiseBelowThresholdAndResetsCleanly() {
        val gate = FrameGate(changeThreshold = 0.05, sampleStride = 1)
        val baseline = ByteArray(64) { 100 }
        val tinyChange = ByteArray(64) { 102 } // delta = 2 / 255 = 0.0078 < 0.05

        assertTrue(gate.shouldSendLuma(baseline))
        assertFalse(gate.shouldSendLuma(tinyChange))

        gate.reset()
        assertTrue(gate.shouldSendLuma(tinyChange))
    }

    @Test
    fun acceptsFrameWhenSizeChanges() {
        val gate = FrameGate(changeThreshold = 0.5, sampleStride = 4)
        assertTrue(gate.shouldSend(ByteArray(32) { 1 }))
        assertTrue(gate.shouldSend(ByteArray(64) { 1 }))
    }
}
