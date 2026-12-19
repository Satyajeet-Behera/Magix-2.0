package app.freefall.android.security

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class KillSwitchControllerTest {

    @Test
    fun triggerUpdatesStateInvokesCallbacksAndSurvivesFaultyListener() {
        KillSwitchController.reset()
        var calledCount = 0
        val faultyCallback: () -> Unit = { error("simulated failure") }
        val healthyCallback: () -> Unit = { calledCount += 1 }

        KillSwitchController.registerStopCallback(faultyCallback)
        KillSwitchController.registerStopCallback(healthyCallback)
        try {
            assertFalse(KillSwitchController.isStopped.value)
            assertNull(KillSwitchController.lastReason.value)

            KillSwitchController.trigger("Double Esc pressed")

            assertTrue(KillSwitchController.isStopped.value)
            assertEquals("Double Esc pressed", KillSwitchController.lastReason.value)
            assertEquals(1, calledCount)

            KillSwitchController.reset()
            assertFalse(KillSwitchController.isStopped.value)
            assertNull(KillSwitchController.lastReason.value)
        } finally {
            KillSwitchController.unregisterStopCallback(faultyCallback)
            KillSwitchController.unregisterStopCallback(healthyCallback)
            KillSwitchController.reset()
        }
    }

    @Test
    fun unregisteredCallbackIsNotInvoked() {
        KillSwitchController.reset()
        var called = false
        val callback: () -> Unit = { called = true }

        KillSwitchController.registerStopCallback(callback)
        KillSwitchController.unregisterStopCallback(callback)
        try {
            KillSwitchController.trigger("STOP button")
            assertFalse(called)
        } finally {
            KillSwitchController.reset()
        }
    }
}
