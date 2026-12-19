package app.freefall.android.security

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Test

class KeystoreSecretStoreRedactTest {

    @Test
    fun redactsAllKnownSecretsLongestFirst() {
        val shortKey = "nvapi-1234"
        val longKey = "nvapi-1234-5678-secret"
        val message = "Auth failed for $longKey and fallback $shortKey"

        val redacted = KeystoreSecretStore.redactSecrets(message, listOf(shortKey, longKey))

        assertFalse(redacted.contains(longKey))
        assertFalse(redacted.contains(shortKey))
        assertEquals(
            "Auth failed for [REDACTED] and fallback [REDACTED]",
            redacted,
        )
    }

    @Test
    fun leavesTextUnchangedWhenSecretsEmptyOrTooShort() {
        val text = "status=200 ok"
        assertEquals(text, KeystoreSecretStore.redactSecrets(text, emptyList()))
        assertEquals(text, KeystoreSecretStore.redactSecrets(text, listOf("", "  ", "ok")))
    }
}
