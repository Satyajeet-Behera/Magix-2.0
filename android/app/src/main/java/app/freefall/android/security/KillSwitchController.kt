package app.freefall.android.security

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import java.util.concurrent.CopyOnWriteArrayList

/**
 * Global emergency kill switch coordinating instant stop across accessibility actions,
 * screen capture, networking, and UI overlays.
 */
object KillSwitchController {

    private val _isStopped = MutableStateFlow(false)
    val isStopped: StateFlow<Boolean> = _isStopped.asStateFlow()

    private val _lastReason = MutableStateFlow<String?>(null)
    val lastReason: StateFlow<String?> = _lastReason.asStateFlow()

    private val callbacks = CopyOnWriteArrayList<() -> Unit>()

    fun trigger(reason: String) {
        _lastReason.value = reason.ifBlank { "Manual stop" }
        _isStopped.value = true
        for (callback in callbacks) {
            try {
                callback()
            } catch (_: Throwable) {
                // One failing callback must never block other stop handlers.
            }
        }
    }

    fun reset() {
        _isStopped.value = false
        _lastReason.value = null
    }

    fun registerStopCallback(callback: () -> Unit) {
        callbacks.addIfAbsent(callback)
    }

    fun unregisterStopCallback(callback: () -> Unit) {
        callbacks.remove(callback)
    }
}
