package app.freefall.android.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Home
import androidx.compose.material.icons.filled.Lock
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import app.freefall.android.network.Provider
import app.freefall.android.security.KillSwitchController
import app.freefall.android.security.SafetyDecision
import app.freefall.android.ui.screens.FreefallMode
import app.freefall.android.ui.screens.HomeScreen
import app.freefall.android.ui.screens.PermissionStatusState
import app.freefall.android.ui.screens.PermissionsScreen
import app.freefall.android.ui.screens.SettingsScreen
import app.freefall.android.ui.screens.TaskLogEntry
import app.freefall.android.ui.theme.FreefallDanger

enum class FreefallTab(
    val label: String,
    val icon: ImageVector,
) {
    HOME("Home", Icons.Default.Home),
    PERMISSIONS("Permissions", Icons.Default.Lock),
    SETTINGS("Settings", Icons.Default.Settings),
}

/**
 * Pending explicit user confirmation modal triggered whenever [SafetyGate] returns CONFIRM.
 */
data class PendingConfirmation(
    val actionSummary: String,
    val decision: SafetyDecision,
)

/**
 * Root Jetpack Compose shell for Freefall Android.
 *
 * Includes:
 * - Bottom navigation across Home, Permissions, and Settings
 * - Prominent persistent STOP bar whenever capture or an AI task is active
 * - Explicit Confirmation AlertDialog modal whenever SafetyGate returns CONFIRM
 */
@Composable
fun FreefallApp(
    selectedMode: FreefallMode,
    driveConsentGranted: Boolean,
    promptText: String,
    isTaskActive: Boolean,
    isCapturing: Boolean,
    isKillSwitchStopped: Boolean,
    killSwitchReason: String?,
    taskLog: List<TaskLogEntry>,
    permissionStatus: PermissionStatusState,
    selectedProvider: Provider,
    hasSavedKey: Boolean,
    testKeyStatus: String?,
    testKeySuccess: Boolean?,
    isTestingKey: Boolean,
    defaultExclusions: List<String>,
    customExclusions: List<String>,
    pendingConfirmation: PendingConfirmation?,
    onPromptChange: (String) -> Unit,
    onSelectMode: (FreefallMode) -> Unit,
    onGrantDriveConsent: () -> Unit,
    onRunTask: () -> Unit,
    onRequestScreenCapture: () -> Unit,
    onStopScreenCapture: () -> Unit,
    onResetKillSwitch: () -> Unit,
    onOpenAccessibilitySettings: () -> Unit,
    onOpenNotificationSettings: () -> Unit,
    onRequestNotifications: () -> Unit,
    onRequestMicrophone: () -> Unit,
    onOpenAppDetails: () -> Unit,
    onRefreshPermissions: () -> Unit,
    onSelectProvider: (Provider) -> Unit,
    onSaveApiKey: (Provider, String) -> Unit,
    onDeleteApiKey: (Provider) -> Unit,
    onTestApiKey: (Provider, String) -> Unit,
    onAddCustomExclusion: (String) -> Unit,
    onRemoveCustomExclusion: (String) -> Unit,
    onConfirmAction: () -> Unit,
    onDenyAction: () -> Unit,
) {
    var currentTab by remember { mutableStateOf(FreefallTab.HOME) }
    val showStopBar = isCapturing || isTaskActive

    if (pendingConfirmation != null) {
        AlertDialog(
            onDismissRequest = onDenyAction,
            title = { Text("Confirmation Required") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        text = pendingConfirmation.decision.reason,
                        style = MaterialTheme.typography.bodyMedium,
                    )
                    Surface(
                        color = MaterialTheme.colorScheme.surfaceVariant,
                        shape = MaterialTheme.shapes.small,
                    ) {
                        Text(
                            text = pendingConfirmation.actionSummary,
                            style = MaterialTheme.typography.bodySmall,
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(10.dp),
                        )
                    }
                    Text(
                        text = "Approve only if you explicitly intend to perform this action.",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            },
            confirmButton = {
                Button(
                    onClick = onConfirmAction,
                    colors = ButtonDefaults.buttonColors(containerColor = FreefallDanger),
                ) {
                    Text("Approve")
                }
            },
            dismissButton = {
                TextButton(onClick = onDenyAction) {
                    Text("Block")
                }
            },
        )
    }

    Scaffold(
        topBar = {
            if (showStopBar) {
                PersistentStopBar(
                    isCapturing = isCapturing,
                    isTaskActive = isTaskActive,
                    onStopClick = {
                        KillSwitchController.trigger("In-app STOP button")
                    },
                )
            }
        },
        bottomBar = {
            NavigationBar {
                FreefallTab.entries.forEach { tab ->
                    NavigationBarItem(
                        selected = currentTab == tab,
                        onClick = { currentTab = tab },
                        icon = { Icon(tab.icon, contentDescription = tab.label) },
                        label = { Text(tab.label) },
                    )
                }
            }
        },
    ) { innerPadding ->
        Box(
            modifier = Modifier
                .fillMaxSize()
                .padding(innerPadding),
        ) {
            when (currentTab) {
                FreefallTab.HOME -> HomeScreen(
                    selectedMode = selectedMode,
                    driveConsentGranted = driveConsentGranted,
                    promptText = promptText,
                    isTaskActive = isTaskActive,
                    isCapturing = isCapturing,
                    isAccessibilityConnected = permissionStatus.accessibilityConnected,
                    isKillSwitchStopped = isKillSwitchStopped,
                    killSwitchReason = killSwitchReason,
                    taskLog = taskLog,
                    onPromptChange = onPromptChange,
                    onSelectMode = onSelectMode,
                    onGrantDriveConsent = onGrantDriveConsent,
                    onRunTask = onRunTask,
                    onStartCapture = onRequestScreenCapture,
                    onStopCapture = onStopScreenCapture,
                    onResetKillSwitch = onResetKillSwitch,
                )

                FreefallTab.PERMISSIONS -> PermissionsScreen(
                    status = permissionStatus,
                    onOpenAccessibilitySettings = onOpenAccessibilitySettings,
                    onRequestScreenCapture = onRequestScreenCapture,
                    onStopScreenCapture = onStopScreenCapture,
                    onOpenNotificationSettings = onOpenNotificationSettings,
                    onRequestNotifications = onRequestNotifications,
                    onRequestMicrophone = onRequestMicrophone,
                    onOpenAppDetails = onOpenAppDetails,
                    onRefresh = onRefreshPermissions,
                )

                FreefallTab.SETTINGS -> SettingsScreen(
                    selectedProvider = selectedProvider,
                    hasSavedKey = hasSavedKey,
                    testKeyStatus = testKeyStatus,
                    testKeySuccess = testKeySuccess,
                    isTestingKey = isTestingKey,
                    defaultExclusions = defaultExclusions,
                    customExclusions = customExclusions,
                    onSelectProvider = onSelectProvider,
                    onSaveApiKey = onSaveApiKey,
                    onDeleteApiKey = onDeleteApiKey,
                    onTestApiKey = onTestApiKey,
                    onAddCustomExclusion = onAddCustomExclusion,
                    onRemoveCustomExclusion = onRemoveCustomExclusion,
                )
            }
        }
    }
}

@Composable
private fun PersistentStopBar(
    isCapturing: Boolean,
    isTaskActive: Boolean,
    onStopClick: () -> Unit,
) {
    val statusText = when {
        isCapturing && isTaskActive -> "Capture & task active"
        isCapturing -> "Screen capture active"
        else -> "AI task active"
    }
    Surface(
        color = FreefallDanger,
        contentColor = Color.White,
        shadowElevation = 4.dp,
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 10.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = statusText,
                style = MaterialTheme.typography.titleSmall,
                fontWeight = FontWeight.SemiBold,
            )
            Button(
                onClick = onStopClick,
                colors = ButtonDefaults.buttonColors(
                    containerColor = Color.White,
                    contentColor = FreefallDanger,
                ),
            ) {
                Text(
                    text = "STOP",
                    fontWeight = FontWeight.Bold,
                )
            }
        }
    }
}
