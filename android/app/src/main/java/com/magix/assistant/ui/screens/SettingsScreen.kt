package com.magix.assistant.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AssistChip
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.InputChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.dp
import com.magix.assistant.network.Provider
import com.magix.assistant.ui.theme.MagixCyan
import com.magix.assistant.ui.theme.MagixDanger
import com.magix.assistant.ui.theme.MagixHudBorder
import com.magix.assistant.ui.theme.MagixSuccess

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun SettingsScreen(
    selectedProvider: Provider,
    hasSavedKey: Boolean,
    testKeyStatus: String?,
    testKeySuccess: Boolean?,
    isTestingKey: Boolean,
    defaultExclusions: List<String>,
    customExclusions: List<String>,
    onSelectProvider: (Provider) -> Unit,
    onSaveApiKey: (Provider, String) -> Unit,
    onDeleteApiKey: (Provider) -> Unit,
    onTestApiKey: (Provider, String) -> Unit,
    onAddCustomExclusion: (String) -> Unit,
    onRemoveCustomExclusion: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    var apiKeyDraft by remember(selectedProvider) { mutableStateOf("") }
    var showApiKey by remember { mutableStateOf(false) }
    var exclusionDraft by remember { mutableStateOf("") }
    val canSaveKey by remember { derivedStateOf { apiKeyDraft.isNotBlank() } }
    val canTestKey by remember(isTestingKey, hasSavedKey, selectedProvider) {
        derivedStateOf {
            !isTestingKey &&
                (apiKeyDraft.isNotBlank() || hasSavedKey || !selectedProvider.requiresApiKey)
        }
    }
    val canAddExclusion by remember { derivedStateOf { exclusionDraft.isNotBlank() } }

    LaunchedEffect(selectedProvider) {
        apiKeyDraft = ""
        showApiKey = false
    }

    Column(
        modifier = modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text(
            text = "Settings",
            style = MaterialTheme.typography.headlineSmall,
            color = MagixCyan,
        )

        // Provider & Keystore API Key card
        Card(
            modifier = Modifier.fillMaxWidth(),
            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
            border = BorderStroke(1.dp, MagixHudBorder),
            elevation = CardDefaults.cardElevation(defaultElevation = 1.dp),
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Text(
                    text = "Model Provider",
                    style = MaterialTheme.typography.titleMedium,
                )
                Text(
                    text = "Keys are encrypted in AndroidKeyStore (AES-256-GCM) and never logged. " +
                        "Outbound calls are restricted to approved HTTPS hosts (or loopback for Ollama).",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )

                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Provider.entries.forEach { provider ->
                        FilterChip(
                            selected = selectedProvider == provider,
                            onClick = { onSelectProvider(provider) },
                            label = { Text(provider.displayName) },
                        )
                    }
                }

                Text(
                    text = "Endpoint: ${selectedProvider.baseUrl}${selectedProvider.testPath}",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )

                OutlinedTextField(
                    value = apiKeyDraft,
                    onValueChange = { apiKeyDraft = it },
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                    label = {
                        Text(
                            if (hasSavedKey) {
                                "${selectedProvider.displayName} API Key (saved — enter new to replace)"
                            } else if (!selectedProvider.requiresApiKey) {
                                "${selectedProvider.displayName} API Key (optional)"
                            } else {
                                "${selectedProvider.displayName} API Key"
                            },
                        )
                    },
                    placeholder = {
                        Text(if (hasSavedKey) "••••••••••••" else "Paste API key")
                    },
                    visualTransformation = if (showApiKey) {
                        VisualTransformation.None
                    } else {
                        PasswordVisualTransformation()
                    },
                    trailingIcon = {
                        TextButton(onClick = { showApiKey = !showApiKey }) {
                            Text(if (showApiKey) "Hide" else "Show")
                        }
                    },
                )

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Button(
                        onClick = {
                            onSaveApiKey(selectedProvider, apiKeyDraft)
                            apiKeyDraft = ""
                        },
                        enabled = canSaveKey,
                    ) {
                        Text("Save Key")
                    }
                    OutlinedButton(
                        onClick = { onTestApiKey(selectedProvider, apiKeyDraft) },
                        enabled = canTestKey,
                    ) {
                        Text(if (isTestingKey) "Testing…" else "Test Key")
                    }
                    if (hasSavedKey) {
                        TextButton(
                            onClick = { onDeleteApiKey(selectedProvider) },
                        ) {
                            Text("Remove", color = MagixDanger)
                        }
                    }
                }

                if (testKeyStatus != null) {
                    Text(
                        text = testKeyStatus,
                        style = MaterialTheme.typography.bodySmall,
                        color = when (testKeySuccess) {
                            true -> MagixSuccess
                            false -> MagixDanger
                            null -> MaterialTheme.colorScheme.onSurfaceVariant
                        },
                    )
                }
            }
        }

        // Privacy Exclusion List card
        Card(
            modifier = Modifier.fillMaxWidth(),
            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
            border = BorderStroke(1.dp, MagixHudBorder),
            elevation = CardDefaults.cardElevation(defaultElevation = 1.dp),
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Text(
                    text = "Privacy Exclusion List",
                    style = MaterialTheme.typography.titleMedium,
                )
                Text(
                    text = "Screen capture, UI reads, and AI actions are automatically blocked " +
                        "whenever the active package or window title matches a rule below.",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )

                Text(
                    text = "Built-in rules (${defaultExclusions.size})",
                    style = MaterialTheme.typography.titleSmall,
                )
                FlowRow(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    defaultExclusions.forEach { rule ->
                        key(rule) {
                            AssistChip(
                                onClick = {},
                                enabled = false,
                                label = { Text(rule) },
                            )
                        }
                    }
                }

                HorizontalDivider(color = MaterialTheme.colorScheme.outline.copy(alpha = 0.4f))

                Text(
                    text = "Custom packages / keywords (${customExclusions.size})",
                    style = MaterialTheme.typography.titleSmall,
                )
                if (customExclusions.isEmpty()) {
                    Text(
                        text = "No custom exclusions added.",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                } else {
                    FlowRow(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        verticalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        customExclusions.forEach { rule ->
                            key(rule) {
                                InputChip(
                                    selected = false,
                                    onClick = { onRemoveCustomExclusion(rule) },
                                    label = { Text("$rule ×") },
                                )
                            }
                        }
                    }
                }

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    OutlinedTextField(
                        value = exclusionDraft,
                        onValueChange = { exclusionDraft = it },
                        modifier = Modifier.weight(1f),
                        singleLine = true,
                        placeholder = { Text("e.g. com.example.bank") },
                    )
                    Button(
                        onClick = {
                            onAddCustomExclusion(exclusionDraft)
                            exclusionDraft = ""
                        },
                        enabled = canAddExclusion,
                    ) {
                        Text("Add")
                    }
                }
            }
        }

        Spacer(modifier = Modifier.height(8.dp))
    }
}
