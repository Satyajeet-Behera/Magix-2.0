package app.freefall.android

import android.Manifest
import android.app.Activity
import android.content.Context
import android.content.Intent
import android.media.projection.MediaProjectionManager
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.ContextCompat
import androidx.lifecycle.lifecycleScope
import app.freefall.android.network.Provider
import app.freefall.android.network.ProviderClient
import app.freefall.android.security.KeystoreSecretStore
import app.freefall.android.security.KillSwitchController
import app.freefall.android.security.PrivacyExclusionList
import app.freefall.android.security.SafetyGate
import app.freefall.android.security.Verdict
import app.freefall.android.services.FreefallAccessibilityService
import app.freefall.android.services.PermissionHelper
import app.freefall.android.services.ScreenCaptureService
import app.freefall.android.ui.FreefallApp
import app.freefall.android.ui.PendingConfirmation
import app.freefall.android.ui.screens.FreefallMode
import app.freefall.android.ui.screens.PermissionStatusState
import app.freefall.android.ui.screens.TaskLogEntry
import app.freefall.android.ui.theme.FreefallTheme
import kotlinx.coroutines.launch
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * Single-activity Compose entry point for Freefall Android.
 *
 * Handles:
 * - Fresh per-session MediaProjection consent via [ActivityResultContracts.StartActivityForResult]
 * - Runtime POST_NOTIFICATIONS (API 33+) and RECORD_AUDIO (optional) permissions
 * - Wiring UI actions to [ScreenCaptureService], [FreefallAccessibilityService],
 *   [PermissionHelper], [KeystoreSecretStore], [PrivacyExclusionList], [SafetyGate],
 *   [KillSwitchController], and [ProviderClient]
 */
class MainActivity : ComponentActivity() {

    private lateinit var secretStore: KeystoreSecretStore
    private lateinit var exclusionList: PrivacyExclusionList
    private val providerClient = ProviderClient()

    private val timeFormat = SimpleDateFormat("HH:mm:ss", Locale.US)

    private var selectedMode by mutableStateOf(FreefallMode.DRY_RUN)
    private var driveConsentGranted by mutableStateOf(false)
    private var promptText by mutableStateOf("")
    private var isTaskActive by mutableStateOf(false)
    private val taskLog = mutableStateListOf<TaskLogEntry>()

    private var accessibilityEnabled by mutableStateOf(false)
    private var notificationsGranted by mutableStateOf(false)
    private var microphoneGranted by mutableStateOf(false)

    private var selectedProvider by mutableStateOf(Provider.DEFAULT)
    private var savedProviderKeys by mutableStateOf<Set<String>>(emptySet())
    private var testKeyStatus by mutableStateOf<String?>(null)
    private var testKeySuccess by mutableStateOf<Boolean?>(null)
    private var isTestingKey by mutableStateOf(false)

    private var customExclusions by mutableStateOf<List<String>>(emptyList())
    private var pendingConfirmation by mutableStateOf<PendingConfirmation?>(null)
    private var pendingConfirmedAction: (() -> Unit)? = null

    private val killSwitchStopCallback: () -> Unit = {
        runOnUiThread {
            if (isTaskActive) {
                isTaskActive = false
            }
            pendingConfirmation = null
            pendingConfirmedAction = null
            val reason = KillSwitchController.lastReason.value ?: "Manual stop"
            appendLog("Stopped: $reason", isWarning = true)
        }
    }

    private val screenCaptureLauncher = registerForActivityResult(
        ActivityResultContracts.StartActivityForResult(),
    ) { result ->
        val data = result.data
        if (result.resultCode == Activity.RESULT_OK && data != null) {
            KillSwitchController.reset()
            val intent = Intent(this, ScreenCaptureService::class.java).apply {
                action = ScreenCaptureService.ACTION_START_CAPTURE
                putExtra(ScreenCaptureService.EXTRA_RESULT_CODE, result.resultCode)
                putExtra(ScreenCaptureService.EXTRA_RESULT_DATA, data)
            }
            ContextCompat.startForegroundService(this, intent)
            appendLog("Screen capture started (per-session consent).")
        } else {
            appendLog("Screen capture consent cancelled.", isWarning = true)
        }
    }

    private val notificationsPermissionLauncher = registerForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { granted ->
        refreshPermissions()
        appendLog(
            if (granted) "Notification permission granted." else "Notification permission denied.",
            isWarning = !granted,
        )
    }

    private val microphonePermissionLauncher = registerForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { granted ->
        refreshPermissions()
        appendLog(
            if (granted) "Microphone permission granted." else "Microphone permission denied.",
            isWarning = !granted,
        )
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        secretStore = KeystoreSecretStore(this)
        exclusionList = PrivacyExclusionList.fromPreferences(this)
        customExclusions = exclusionList.customRules()
        refreshSavedKeys()
        refreshPermissions()
        KillSwitchController.registerStopCallback(killSwitchStopCallback)

        setContent {
            val isCapturing by ScreenCaptureService.isCapturing.collectAsState()
            val isAccessibilityConnected by FreefallAccessibilityService.isConnected.collectAsState()
            val isKillSwitchStopped by KillSwitchController.isStopped.collectAsState()
            val killSwitchReason by KillSwitchController.lastReason.collectAsState()

            val permissionStatus = PermissionStatusState(
                accessibilityEnabled = accessibilityEnabled,
                accessibilityConnected = isAccessibilityConnected,
                screenCaptureActive = isCapturing,
                notificationsGranted = notificationsGranted,
                microphoneGranted = microphoneGranted,
            )

            FreefallTheme {
                FreefallApp(
                    selectedMode = selectedMode,
                    driveConsentGranted = driveConsentGranted,
                    promptText = promptText,
                    isTaskActive = isTaskActive,
                    isCapturing = isCapturing,
                    isKillSwitchStopped = isKillSwitchStopped,
                    killSwitchReason = killSwitchReason,
                    taskLog = taskLog,
                    permissionStatus = permissionStatus,
                    selectedProvider = selectedProvider,
                    hasSavedKey = selectedProvider.secretKeyName in savedProviderKeys,
                    testKeyStatus = testKeyStatus,
                    testKeySuccess = testKeySuccess,
                    isTestingKey = isTestingKey,
                    defaultExclusions = exclusionList.defaultRules,
                    customExclusions = customExclusions,
                    pendingConfirmation = pendingConfirmation,
                    onPromptChange = { promptText = it },
                    onSelectMode = { mode ->
                        selectedMode = mode
                        appendLog("Mode set to ${mode.label}.")
                    },
                    onGrantDriveConsent = {
                        driveConsentGranted = true
                        appendLog("Drive mode consent granted for this session.")
                    },
                    onRunTask = ::handleRunTask,
                    onRequestScreenCapture = ::requestScreenCapture,
                    onStopScreenCapture = ::stopScreenCapture,
                    onResetKillSwitch = {
                        KillSwitchController.reset()
                        appendLog("Kill switch reset and armed.")
                    },
                    onOpenAccessibilitySettings = {
                        startActivity(PermissionHelper.accessibilitySettingsIntent())
                    },
                    onOpenNotificationSettings = {
                        startActivity(PermissionHelper.notificationSettingsIntent(this))
                    },
                    onRequestNotifications = ::requestNotificationsPermission,
                    onRequestMicrophone = {
                        microphonePermissionLauncher.launch(Manifest.permission.RECORD_AUDIO)
                    },
                    onOpenAppDetails = {
                        startActivity(PermissionHelper.appDetailsSettingsIntent(this))
                    },
                    onRefreshPermissions = ::refreshPermissions,
                    onSelectProvider = { provider ->
                        selectedProvider = provider
                        testKeyStatus = null
                        testKeySuccess = null
                    },
                    onSaveApiKey = ::saveApiKey,
                    onDeleteApiKey = ::deleteApiKey,
                    onTestApiKey = ::testApiKey,
                    onAddCustomExclusion = ::addCustomExclusion,
                    onRemoveCustomExclusion = ::removeCustomExclusion,
                    onConfirmAction = {
                        val action = pendingConfirmedAction
                        pendingConfirmation = null
                        pendingConfirmedAction = null
                        action?.invoke()
                    },
                    onDenyAction = {
                        pendingConfirmation = null
                        pendingConfirmedAction = null
                        appendLog("Action cancelled by user confirmation gate.", isWarning = true)
                    },
                )
            }
        }
    }

    override fun onResume() {
        super.onResume()
        refreshPermissions()
    }

    override fun onDestroy() {
        KillSwitchController.unregisterStopCallback(killSwitchStopCallback)
        super.onDestroy()
    }

    private fun handleRunTask() {
        val summary = promptText.trim()
        if (summary.isEmpty()) return

        if (KillSwitchController.isStopped.value) {
            appendLog("Reset the kill switch before starting a task.", isWarning = true)
            return
        }

        val activePkg = FreefallAccessibilityService.currentPackageName.value
        val activeTitle = FreefallAccessibilityService.currentWindowTitle.value
        val matchedRule = exclusionList.matchedRule(activePkg, activeTitle)
        if (matchedRule != null) {
            appendLog("Blocked by privacy exclusion rule: $matchedRule", isError = true)
            return
        }

        val decision = SafetyGate.evaluateAction(actionSummary = summary)
        when (decision.verdict) {
            Verdict.DENY -> {
                appendLog("SafetyGate DENIED: ${decision.reason}", isError = true)
            }

            Verdict.CONFIRM -> {
                pendingConfirmedAction = { executeTaskStep(summary) }
                pendingConfirmation = PendingConfirmation(
                    actionSummary = summary,
                    decision = decision,
                )
                appendLog("Awaiting confirmation: ${decision.reason}", isWarning = true)
            }

            Verdict.ALLOW -> {
                executeTaskStep(summary)
            }
        }
    }

    private fun executeTaskStep(summary: String) {
        isTaskActive = true
        appendLog("[${selectedMode.label}] Accepted: $summary")
        if (selectedMode == FreefallMode.DRIVE && !FreefallAccessibilityService.isConnected.value) {
            appendLog(
                "Accessibility service is not connected; enable it in Permissions for gestures.",
                isWarning = true,
            )
        }
    }

    private fun requestScreenCapture() {
        val manager = getSystemService(Context.MEDIA_PROJECTION_SERVICE) as? MediaProjectionManager
        if (manager == null) {
            appendLog("MediaProjection is unavailable on this device.", isError = true)
            return
        }
        screenCaptureLauncher.launch(manager.createScreenCaptureIntent())
    }

    private fun stopScreenCapture() {
        val intent = Intent(this, ScreenCaptureService::class.java).apply {
            action = ScreenCaptureService.ACTION_STOP_CAPTURE
        }
        startService(intent)
        appendLog("Screen capture stop requested.")
    }

    private fun requestNotificationsPermission() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            notificationsPermissionLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
        } else {
            startActivity(PermissionHelper.notificationSettingsIntent(this))
        }
    }

    private fun refreshPermissions() {
        accessibilityEnabled = PermissionHelper.isAccessibilityEnabled(this)
        notificationsGranted = PermissionHelper.areNotificationsGranted(this)
        microphoneGranted = PermissionHelper.isMicrophoneGranted(this)
    }

    private fun refreshSavedKeys() {
        val known = Provider.entries.map { it.secretKeyName }
        savedProviderKeys = secretStore.savedAccounts(known).toSet()
    }

    private fun saveApiKey(provider: Provider, rawKey: String) {
        val trimmed = rawKey.trim()
        if (trimmed.isEmpty()) return
        try {
            secretStore.saveSecret(provider.secretKeyName, trimmed)
            refreshSavedKeys()
            testKeyStatus = "${provider.displayName} key saved in AndroidKeyStore."
            testKeySuccess = true
            appendLog("Saved encrypted API key for ${provider.displayName}.")
        } catch (t: Throwable) {
            val redacted = KeystoreSecretStore.redactSecrets(
                t.message ?: "Keystore error",
                listOf(trimmed),
            )
            testKeyStatus = "Could not save key: $redacted"
            testKeySuccess = false
        }
    }

    private fun deleteApiKey(provider: Provider) {
        secretStore.deleteSecret(provider.secretKeyName)
        refreshSavedKeys()
        testKeyStatus = "${provider.displayName} key removed."
        testKeySuccess = null
        appendLog("Removed API key for ${provider.displayName}.")
    }

    private fun testApiKey(provider: Provider, draftKey: String) {
        val keyToTest = draftKey.trim().ifEmpty {
            secretStore.readSecret(provider.secretKeyName).orEmpty()
        }
        isTestingKey = true
        testKeyStatus = "Testing ${provider.displayName}…"
        testKeySuccess = null

        lifecycleScope.launch {
            val result = providerClient.testConnectivity(provider, keyToTest)
            isTestingKey = false
            result
                .onSuccess { message ->
                    testKeyStatus = message
                    testKeySuccess = true
                    appendLog(message)
                }
                .onFailure { error ->
                    val msg = KeystoreSecretStore.redactSecrets(
                        error.message ?: "Connectivity check failed",
                        if (keyToTest.isNotEmpty()) listOf(keyToTest) else emptyList(),
                    )
                    testKeyStatus = msg
                    testKeySuccess = false
                    appendLog(msg, isError = true)
                }
        }
    }

    private fun addCustomExclusion(rule: String) {
        if (exclusionList.addCustomRule(rule)) {
            exclusionList.saveCustomRules(this)
            FreefallAccessibilityService.instance?.reloadExclusions()
            customExclusions = exclusionList.customRules()
            appendLog("Added privacy exclusion rule.")
        }
    }

    private fun removeCustomExclusion(rule: String) {
        if (exclusionList.removeCustomRule(rule)) {
            exclusionList.saveCustomRules(this)
            FreefallAccessibilityService.instance?.reloadExclusions()
            customExclusions = exclusionList.customRules()
            appendLog("Removed privacy exclusion rule.")
        }
    }

    private fun appendLog(
        message: String,
        isWarning: Boolean = false,
        isError: Boolean = false,
    ) {
        val stamp = timeFormat.format(Date())
        taskLog.add(
            TaskLogEntry(
                timestamp = stamp,
                message = message,
                isWarning = isWarning,
                isError = isError,
            ),
        )
        if (taskLog.size > MAX_LOG_ENTRIES) {
            taskLog.removeAt(0)
        }
    }

    companion object {
        private const val MAX_LOG_ENTRIES = 60
    }
}
