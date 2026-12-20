package com.magix.assistant.ui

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
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.derivedStateOf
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
import com.magix.assistant.network.Provider
import com.magix.assistant.security.KillSwitchController
import com.magix.assistant.security.SafetyDecision
import com.magix.assistant.ui.screens.MagixMode
import com.magix.assistant.ui.screens.HomeScreen
import com.magix.assistant.ui.screens.PermissionStatusState
import com.magix.assistant.ui.screens.PermissionsScreen
import com.magix.assistant.ui.screens.SettingsScreen
import com.magix.assistant.ui.screens.TaskLogEntry
import com.magix.assistant.ui.theme.MagixCyan
import com.magix.assistant.ui.theme.MagixDanger
import com.magix.assistant.ui.theme.MagixNavySurface

enum class MagixTab(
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
@Immutable
data class PendingConfirmation(
    val actionSummary: String,
    val decision: SafetyDecision,
)

/**
 * Root Jetpack Compose shell for Magix Android.
 *
 * Includes:
 * - Bottom navigation across Home, Permissions, and Settings
 * - Prominent persistent STOP bar whenever capture or an AI task is active
 * - Explicit Confirmation AlertDialog modal whenever SafetyGate returns CONFIRM
 */
@Composable
fun MagixApp(
    selectedMode: MagixMode,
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
    onSelectMode: (MagixMode) -> Unit,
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
    var currentTab by remember { mutableStateOf(MagixTab.HOME) }
    val showStopBar by remember(isCapturing, isTaskActive) {
        derivedStateOf { isCapturing || isTaskActive }
    }
    val onStopClick = remember {
        { KillSwitchController.trigger("In-app STOP button") }
    }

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
                    colors = ButtonDefaults.buttonColors(containerColor = MagixDanger),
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
                    onStopClick = onStopClick,
                )
            }
        },
        bottomBar = {
            NavigationBar(
                containerColor = MagixNavySurface,
                contentColor = MagixCyan,
            ) {
                MagixTab.entries.forEach { tab ->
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
                MagixTab.HOME -> HomeScreen(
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

                MagixTab.PERMISSIONS -> PermissionsScreen(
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

                MagixTab.SETTINGS -> SettingsScreen(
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
        color = MagixDanger,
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
                    contentColor = MagixDanger,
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
