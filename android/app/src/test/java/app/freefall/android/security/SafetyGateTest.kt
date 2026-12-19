package app.freefall.android.security

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Test

class SafetyGateTest {

    @Test
    fun deniesDestructiveShellAndSystemCommands() {
        val destructive = listOf(
            "run rm -rf /sdcard/Downloads",
            "format disk now",
            "format /data",
            "trigger factory reset",
            "wipe data on device",
            "uninstall app com.example.notes",
            "dd if=/dev/zero of=/dev/block/sda",
            "fastboot flashing unlock",
        )
        for (action in destructive) {
            val decision = SafetyGate.evaluateAction(action)
            assertEquals("Expected DENY for: $action", Verdict.DENY, decision.verdict)
            assertNotNull(decision.matchedPattern)
        }
    }

    @Test
    fun requiresConfirmForSensitiveActionsAndPasswordFields() {
        assertEquals(
            Verdict.CONFIRM,
            SafetyGate.evaluateAction("tap field", "Enter value", isPasswordField = true).verdict
        )
        assertEquals(
            Verdict.CONFIRM,
            SafetyGate.evaluateAction("type text", "Enter OTP code").verdict
        )
        assertEquals(
            Verdict.CONFIRM,
            SafetyGate.evaluateAction("tap button", "Delete file").verdict
        )
        assertEquals(
            Verdict.CONFIRM,
            SafetyGate.evaluateAction("tap button", "Send message").verdict
        )
        assertEquals(
            Verdict.CONFIRM,
            SafetyGate.evaluateAction("tap button", "Pay via UPI").verdict
        )
        assertEquals(
            Verdict.CONFIRM,
            SafetyGate.evaluateAction("tap button", "Transfer funds").verdict
        )
    }

    @Test
    fun allowsBenignNavigationAndFormattingActions() {
        assertEquals(
            Verdict.ALLOW,
            SafetyGate.evaluateAction("tap button", "Open settings").verdict
        )
        assertEquals(
            Verdict.ALLOW,
            SafetyGate.evaluateAction("scroll down", "Article feed").verdict
        )
        assertEquals(
            Verdict.ALLOW,
            SafetyGate.evaluateAction("tap menu", "Format text").verdict
        )
    }
}
