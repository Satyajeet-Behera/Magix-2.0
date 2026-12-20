package com.magix.assistant.ui.screens

import androidx.compose.foundation.BorderStroke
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
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.magix.assistant.ui.theme.MagixCyan
import com.magix.assistant.ui.theme.MagixHudBorder
import com.magix.assistant.ui.theme.MagixSuccess
import com.magix.assistant.ui.theme.MagixWarning

/**
 * Snapshot of live Android permission and service states displayed on [PermissionsScreen].
 */
@Immutable
data class PermissionStatusState(
    val accessibilityEnabled: Boolean,
    val accessibilityConnected: Boolean,
    val screenCaptureActive: Boolean,
    val notificationsGranted: Boolean,
    val microphoneGranted: Boolean,
)

@Composable
fun PermissionsScreen(
    status: PermissionStatusState,
    onOpenAccessibilitySettings: () -> Unit,
    onRequestScreenCapture: () -> Unit,
    onStopScreenCapture: () -> Unit,
    onOpenNotificationSettings: () -> Unit,
    onRequestNotifications: () -> Unit,
    onRequestMicrophone: () -> Unit,
    onOpenAppDetails: () -> Unit,
    onRefresh: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = "Permissions",
                    style = MaterialTheme.typography.headlineSmall,
                    color = MagixCyan,
                )
                Text(
                    text = "Review live access status. Magix never grants permissions silently.",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            OutlinedButton(onClick = onRefresh) {
                Text("Refresh")
            }
        }

        val accessibilityBadge = remember(status.accessibilityConnected, status.accessibilityEnabled) {
            when {
                status.accessibilityConnected -> "Active"
                status.accessibilityEnabled -> "Enabled (connecting)"
                else -> "Required"
            }
        }
        PermissionCard(
            title = "Accessibility Service",
            subtitle = "Required for reading visible UI elements (with password masking), " +
                "Drive mode gestures, double-Esc kill switch, and the floating STOP button.",
            isGranted = status.accessibilityEnabled,
            badgeText = accessibilityBadge,
            note = if (!status.accessibilityEnabled) {
                "Android 13+ sideloaded APKs: if greyed out, open App Info → ⋮ → Allow restricted settings."
            } else {
                null
            },
            primaryActionLabel = if (status.accessibilityEnabled) "Open Settings" else "Enable Accessibility",
            onPrimaryAction = onOpenAccessibilitySettings,
            secondaryActionLabel = if (!status.accessibilityEnabled) "App Info" else null,
            onSecondaryAction = if (!status.accessibilityEnabled) onOpenAppDetails else null,
        )

        PermissionCard(
            title = "Screen Capture (MediaProjection)",
            subtitle = "Requested fresh every session via Android's system consent dialog. " +
                "Password regions are blacked out and excluded apps are held.",
            isGranted = status.screenCaptureActive,
            badgeText = if (status.screenCaptureActive) "Capturing" else "Per-session",
            note = "Android never persists screen capture permission across sessions.",
            primaryActionLabel = if (status.screenCaptureActive) "Stop Capture" else "Start Capture",
            onPrimaryAction = if (status.screenCaptureActive) onStopScreenCapture else onRequestScreenCapture,
        )

        PermissionCard(
            title = "Notifications",
            subtitle = "Keeps the persistent STOP action visible in the notification shade " +
                "whenever Screen Capture is running (Android 13+).",
            isGranted = status.notificationsGranted,
            badgeText = if (status.notificationsGranted) "Granted" else "Recommended",
            primaryActionLabel = if (status.notificationsGranted) "Notification Settings" else "Allow Notifications",
            onPrimaryAction = if (status.notificationsGranted) onOpenNotificationSettings else onRequestNotifications,
            secondaryActionLabel = if (!status.notificationsGranted) "Open Settings" else null,
            onSecondaryAction = if (!status.notificationsGranted) onOpenNotificationSettings else null,
        )

        PermissionCard(
            title = "Microphone (Optional)",
            subtitle = "Only needed if you later enable voice commands. Magix does not record " +
                "audio in the background.",
            isGranted = status.microphoneGranted,
            badgeText = if (status.microphoneGranted) "Granted" else "Optional",
            primaryActionLabel = if (status.microphoneGranted) "App Permissions" else "Grant Microphone",
            onPrimaryAction = if (status.microphoneGranted) onOpenAppDetails else onRequestMicrophone,
        )

        Spacer(modifier = Modifier.height(8.dp))
    }
}

@Composable
private fun PermissionCard(
    title: String,
    subtitle: String,
    isGranted: Boolean,
    badgeText: String,
    primaryActionLabel: String,
    onPrimaryAction: () -> Unit,
    note: String? = null,
    secondaryActionLabel: String? = null,
    onSecondaryAction: (() -> Unit)? = null,
) {
    Card(
        modifier = Modifier.fillMaxWidth(),
        colors = CardDefaults.cardColors(
            containerColor = MaterialTheme.colorScheme.surface,
        ),
        border = BorderStroke(1.dp, MagixHudBorder),
        elevation = CardDefaults.cardElevation(defaultElevation = 1.dp),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = title,
                    style = MaterialTheme.typography.titleMedium,
                    modifier = Modifier.weight(1f),
                )
                StatusPill(
                    text = badgeText,
                    isPositive = isGranted,
                )
            }

            Text(
                text = subtitle,
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )

            if (note != null) {
                Text(
                    text = note,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Button(onClick = onPrimaryAction) {
                    Text(primaryActionLabel)
                }
                if (secondaryActionLabel != null && onSecondaryAction != null) {
                    OutlinedButton(onClick = onSecondaryAction) {
                        Text(secondaryActionLabel)
                    }
                }
            }
        }
    }
}

@Composable
private fun StatusPill(
    text: String,
    isPositive: Boolean,
) {
    val containerColor = if (isPositive) {
        MagixSuccess.copy(alpha = 0.14f)
    } else {
        MagixWarning.copy(alpha = 0.16f)
    }
    val contentColor = if (isPositive) {
        MagixSuccess
    } else {
        MagixWarning
    }
    Surface(
        color = containerColor,
        contentColor = contentColor,
        shape = MaterialTheme.shapes.small,
    ) {
        Text(
            text = text,
            style = MaterialTheme.typography.labelMedium,
            fontWeight = FontWeight.SemiBold,
            modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp),
        )
    }
}
