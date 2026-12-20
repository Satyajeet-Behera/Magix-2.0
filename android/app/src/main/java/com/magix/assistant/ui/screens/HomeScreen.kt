package com.magix.assistant.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.magix.assistant.ui.theme.MagixCyan
import com.magix.assistant.ui.theme.MagixDanger
import com.magix.assistant.ui.theme.MagixHudBorder
import com.magix.assistant.ui.theme.MagixSuccess
import com.magix.assistant.ui.theme.MagixWarning

/**
 * Operating modes supported by Magix Android.
 */
enum class MagixMode(
    val label: String,
    val description: String,
    val requiresConsent: Boolean = false,
) {
    DRY_RUN("Dry-run", "Plans and logs steps without touching the screen."),
    BACKGROUND("Background", "Observes screen structure and prepares suggestions."),
    DRIVE("Drive", "Executes taps, text entry, and swipes with SafetyGate checks.", requiresConsent = true),
    GUIDE("Guide", "Shows step-by-step guidance without taking control."),
}

/**
 * A single entry in the active task step log on [HomeScreen].
 */
@Immutable
data class TaskLogEntry(
    val timestamp: String,
    val message: String,
    val isWarning: Boolean = false,
    val isError: Boolean = false,
)

@Composable
fun HomeScreen(
    selectedMode: MagixMode,
    driveConsentGranted: Boolean,
    promptText: String,
    isTaskActive: Boolean,
    isCapturing: Boolean,
    isAccessibilityConnected: Boolean,
    isKillSwitchStopped: Boolean,
    killSwitchReason: String?,
    taskLog: List<TaskLogEntry>,
    onPromptChange: (String) -> Unit,
    onSelectMode: (MagixMode) -> Unit,
    onGrantDriveConsent: () -> Unit,
    onRunTask: () -> Unit,
    onStartCapture: () -> Unit,
    onStopCapture: () -> Unit,
    onResetKillSwitch: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var pendingDriveConsent by remember { mutableStateOf(false) }
    val canRunTask by remember(promptText, isTaskActive) {
        derivedStateOf { promptText.isNotBlank() && !isTaskActive }
    }
    val recentTaskLog = remember(taskLog) { taskLog.takeLast(12).asReversed() }

    if (pendingDriveConsent) {
        AlertDialog(
            onDismissRequest = { pendingDriveConsent = false },
            title = { Text("Enable Drive Mode?") },
            text = {
                Text(
                    "Drive mode allows Magix to tap, type, and swipe through Accessibility " +
                        "using your active prompt. Sensitive actions (deletions, messages, " +
                        "payments/UPI, and passwords) still require explicit confirmation, and " +
                        "you can stop instantly via the STOP button or double-Esc.",
                )
            },
            confirmButton = {
                Button(
                    onClick = {
                        pendingDriveConsent = false
                        onGrantDriveConsent()
                        onSelectMode(MagixMode.DRIVE)
                    },
                ) {
                    Text("I Understand — Enable Drive")
                }
            },
            dismissButton = {
                TextButton(onClick = { pendingDriveConsent = false }) {
                    Text("Cancel")
                }
            },
        )
    }

    Column(
        modifier = modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text(
            text = "MAGIX",
            style = MaterialTheme.typography.headlineSmall,
            color = MagixCyan,
        )

        // Live status badges
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            LiveBadge(
                label = if (isAccessibilityConnected) "Accessibility: Ready" else "Accessibility: Off",
                color = if (isAccessibilityConnected) MagixSuccess else MagixWarning,
            )
            LiveBadge(
                label = if (isCapturing) "Capture: Live" else "Capture: Idle",
                color = if (isCapturing) MagixSuccess else MaterialTheme.colorScheme.onSurfaceVariant,
            )
            LiveBadge(
                label = if (isKillSwitchStopped) "KillSwitch: STOPPED" else "KillSwitch: Armed",
                color = if (isKillSwitchStopped) MagixDanger else MagixSuccess,
            )
        }

        if (isKillSwitchStopped) {
            Card(
                modifier = Modifier.fillMaxWidth(),
                colors = CardDefaults.cardColors(
                    containerColor = MaterialTheme.colorScheme.errorContainer,
                ),
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(12.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = "Stopped by Kill Switch",
                            style = MaterialTheme.typography.titleSmall,
                            color = MaterialTheme.colorScheme.onErrorContainer,
                        )
                        Text(
                            text = killSwitchReason ?: "Manual stop",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onErrorContainer,
                        )
                    }
                    OutlinedButton(onClick = onResetKillSwitch) {
                        Text("Reset")
                    }
                }
            }
        }

        // Mode chips
        Card(
            modifier = Modifier.fillMaxWidth(),
            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
            border = BorderStroke(1.dp, MagixHudBorder),
            elevation = CardDefaults.cardElevation(defaultElevation = 1.dp),
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(
                    text = "Mode",
                    style = MaterialTheme.typography.titleSmall,
                )
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    MagixMode.entries.forEach { mode ->
                        FilterChip(
                            selected = selectedMode == mode,
                            onClick = {
                                if (mode.requiresConsent && !driveConsentGranted) {
                                    pendingDriveConsent = true
                                } else {
                                    onSelectMode(mode)
                                }
                            },
                            label = { Text(mode.label) },
                        )
                    }
                }
                Text(
                    text = selectedMode.description,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }

        // Prompt input & actions
        Card(
            modifier = Modifier.fillMaxWidth(),
            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
            border = BorderStroke(1.dp, MagixHudBorder),
            elevation = CardDefaults.cardElevation(defaultElevation = 1.dp),
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Text(
                    text = "Task Prompt",
                    style = MaterialTheme.typography.titleSmall,
                )
                OutlinedTextField(
                    value = promptText,
                    onValueChange = onPromptChange,
                    modifier = Modifier.fillMaxWidth(),
                    placeholder = { Text("Describe what you want Magix to do…") },
                    minLines = 3,
                    maxLines = 5,
                )
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Button(
                        onClick = onRunTask,
                        enabled = canRunTask,
                        modifier = Modifier.weight(1f),
                    ) {
                        Text(if (isTaskActive) "Running…" else "Run (${selectedMode.label})")
                    }
                    if (isCapturing) {
                        OutlinedButton(
                            onClick = onStopCapture,
                            colors = ButtonDefaults.outlinedButtonColors(
                                contentColor = MagixDanger,
                            ),
                        ) {
                            Text("Stop Capture")
                        }
                    } else {
                        OutlinedButton(onClick = onStartCapture) {
                            Text("Start Capture")
                        }
                    }
                }
            }
        }

        // Active task step log
        Card(
            modifier = Modifier.fillMaxWidth(),
            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
            border = BorderStroke(1.dp, MagixHudBorder),
            elevation = CardDefaults.cardElevation(defaultElevation = 1.dp),
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(
                    text = "Activity Log",
                    style = MaterialTheme.typography.titleSmall,
                )
                if (recentTaskLog.isEmpty()) {
                    Text(
                        text = "No steps yet. Choose a mode, enter a prompt, or start Screen Capture.",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                } else {
                    recentTaskLog.forEachIndexed { index, entry ->
                        if (index > 0) {
                            HorizontalDivider(color = MaterialTheme.colorScheme.outline.copy(alpha = 0.35f))
                        }
                        val messageColor = when {
                            entry.isError -> MagixDanger
                            entry.isWarning -> MagixWarning
                            else -> MaterialTheme.colorScheme.onSurface
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Text(
                                text = entry.timestamp,
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                            Text(
                                text = entry.message,
                                style = MaterialTheme.typography.bodySmall,
                                color = messageColor,
                                modifier = Modifier.weight(1f),
                            )
                        }
                    }
                }
            }
        }

        Spacer(modifier = Modifier.height(8.dp))
    }
}

@Composable
private fun LiveBadge(
    label: String,
    color: androidx.compose.ui.graphics.Color,
) {
    Surface(
        color = color.copy(alpha = 0.14f),
        contentColor = color,
        shape = MaterialTheme.shapes.small,
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelMedium,
            fontWeight = FontWeight.SemiBold,
            modifier = Modifier.padding(horizontal = 10.dp, vertical = 5.dp),
        )
    }
}
