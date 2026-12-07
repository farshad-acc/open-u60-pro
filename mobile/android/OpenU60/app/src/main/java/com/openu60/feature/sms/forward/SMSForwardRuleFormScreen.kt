package com.openu60.feature.sms.forward

import com.openu60.R
import androidx.compose.ui.res.stringResource
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.hilt.navigation.compose.hiltViewModel
import com.openu60.core.model.*

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SMSForwardRuleFormScreen(
    onBack: () -> Unit,
    viewModel: SMSForwardViewModel = hiltViewModel(),
) {
    val state by viewModel.state.collectAsState()

    var name by remember { mutableStateOf("") }

    // Filter state
    var filterType by remember { mutableStateOf("all") }
    var senderPatterns by remember { mutableStateOf("") }
    var contentKeywords by remember { mutableStateOf("") }

    // Destination state
    var destType by remember { mutableStateOf("telegram") }
    var destExpanded by remember { mutableStateOf(false) }

    // Telegram
    var tgBotToken by remember { mutableStateOf("") }
    var tgChatId by remember { mutableStateOf("") }
    var tgSilent by remember { mutableStateOf(false) }

    // Webhook
    var webhookUrl by remember { mutableStateOf("") }
    var webhookMethod by remember { mutableStateOf("POST") }
    var webhookMethodExpanded by remember { mutableStateOf(false) }
    var webhookHeaders by remember { mutableStateOf("") }

    // SMS
    var smsNumber by remember { mutableStateOf("") }

    // ntfy
    var ntfyUrl by remember { mutableStateOf("https://ntfy.sh") }
    var ntfyTopic by remember { mutableStateOf("") }
    var ntfyToken by remember { mutableStateOf("") }

    // Discord
    var discordUrl by remember { mutableStateOf("") }

    // Slack
    var slackUrl by remember { mutableStateOf("") }

    val destTypes = listOf("telegram", "webhook", "sms", "ntfy", "discord", "slack")
    val destLabels = listOf("Telegram", "Webhook", "SMS", "ntfy", "Discord", "Slack")

    fun buildFilter(): SmsFilter = when (filterType) {
        "sender" -> SmsFilter.Sender(senderPatterns.split(",").map { it.trim() }.filter { it.isNotEmpty() })
        "content" -> SmsFilter.Content(contentKeywords.split(",").map { it.trim() }.filter { it.isNotEmpty() })
        "sender_and_content" -> SmsFilter.SenderAndContent(
            patterns = senderPatterns.split(",").map { it.trim() }.filter { it.isNotEmpty() },
            keywords = contentKeywords.split(",").map { it.trim() }.filter { it.isNotEmpty() },
        )
        else -> SmsFilter.All
    }

    fun buildDestination(): ForwardDestination? = when (destType) {
        "telegram" -> if (tgBotToken.isNotBlank() && tgChatId.isNotBlank()) {
            ForwardDestination.Telegram(tgBotToken.trim(), tgChatId.trim(), tgSilent)
        } else null
        "webhook" -> if (webhookUrl.isNotBlank()) {
            val headers = webhookHeaders.lines()
                .mapNotNull { line ->
                    val parts = line.split(":", limit = 2)
                    if (parts.size == 2) HttpHeader(parts[0].trim(), parts[1].trim()) else null
                }
            ForwardDestination.Webhook(webhookUrl.trim(), webhookMethod, headers)
        } else null
        "sms" -> if (smsNumber.isNotBlank()) ForwardDestination.Sms(smsNumber.trim()) else null
        "ntfy" -> if (ntfyUrl.isNotBlank() && ntfyTopic.isNotBlank()) {
            ForwardDestination.Ntfy(ntfyUrl.trim(), ntfyTopic.trim(), ntfyToken.ifBlank { null })
        } else null
        "discord" -> if (discordUrl.isNotBlank()) ForwardDestination.Discord(discordUrl.trim()) else null
        "slack" -> if (slackUrl.isNotBlank()) ForwardDestination.Slack(slackUrl.trim()) else null
        else -> null
    }

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(stringResource(R.string.t_new_rule_ffe0d5fb)) },
                navigationIcon = {
                    IconButton(onClick = onBack) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Back")
                    }
                },
            )
        },
    ) { padding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(padding)
                .verticalScroll(rememberScrollState())
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            // Message
            state.message?.let { msg ->
                Card(
                    colors = CardDefaults.cardColors(
                        containerColor = if (state.messageIsError) MaterialTheme.colorScheme.errorContainer
                        else MaterialTheme.colorScheme.primaryContainer,
                    ),
                ) {
                    Text(
                        msg,
                        modifier = Modifier.padding(16.dp),
                        color = if (state.messageIsError) MaterialTheme.colorScheme.onErrorContainer
                        else MaterialTheme.colorScheme.onPrimaryContainer,
                    )
                }
            }

            // Name
            OutlinedTextField(
                value = name,
                onValueChange = { name = it },
                label = { Text(stringResource(R.string.t_rule_name_3215b81c)) },
                modifier = Modifier.fillMaxWidth(),
                singleLine = true,
            )

            // Filter card
            Card(modifier = Modifier.fillMaxWidth()) {
                Column(modifier = Modifier.padding(16.dp)) {
                    Text(stringResource(R.string.t_filter_d7decf1a), style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
                    Spacer(modifier = Modifier.height(8.dp))

                    listOf(
                        "all" to "All Messages",
                        "sender" to "By Sender",
                        "content" to "By Content",
                        "sender_and_content" to "By Sender & Content",
                    ).forEach { (value, label) ->
                        Row(
                            modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            RadioButton(
                                selected = filterType == value,
                                onClick = { filterType = value },
                            )
                            Spacer(modifier = Modifier.width(8.dp))
                            Text(label)
                        }
                    }

                    if (filterType == "sender" || filterType == "sender_and_content") {
                        Spacer(modifier = Modifier.height(8.dp))
                        OutlinedTextField(
                            value = senderPatterns,
                            onValueChange = { senderPatterns = it },
                            label = { Text(stringResource(R.string.t_sender_patterns_comma_se_05414d48)) },
                            modifier = Modifier.fillMaxWidth(),
                            singleLine = true,
                        )
                    }

                    if (filterType == "content" || filterType == "sender_and_content") {
                        Spacer(modifier = Modifier.height(8.dp))
                        OutlinedTextField(
                            value = contentKeywords,
                            onValueChange = { contentKeywords = it },
                            label = { Text(stringResource(R.string.t_keywords_comma_separated_4772c39c)) },
                            modifier = Modifier.fillMaxWidth(),
                            singleLine = true,
                        )
                    }
                }
            }

            // Destination card
            Card(modifier = Modifier.fillMaxWidth()) {
                Column(modifier = Modifier.padding(16.dp)) {
                    Text(stringResource(R.string.t_destination_d4271349), style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
                    Spacer(modifier = Modifier.height(8.dp))

                    ExposedDropdownMenuBox(
                        expanded = destExpanded,
                        onExpandedChange = { destExpanded = it },
                    ) {
                        OutlinedTextField(
                            value = destLabels[destTypes.indexOf(destType)],
                            onValueChange = {},
                            readOnly = true,
                            label = { Text(stringResource(R.string.t_type_3deb7456)) },
                            trailingIcon = { ExposedDropdownMenuDefaults.TrailingIcon(expanded = destExpanded) },
                            modifier = Modifier.fillMaxWidth().menuAnchor(),
                        )
                        ExposedDropdownMenu(
                            expanded = destExpanded,
                            onDismissRequest = { destExpanded = false },
                        ) {
                            destTypes.forEachIndexed { index, type ->
                                DropdownMenuItem(
                                    text = { Text(destLabels[index]) },
                                    onClick = {
                                        destType = type
                                        destExpanded = false
                                    },
                                )
                            }
                        }
                    }

                    Spacer(modifier = Modifier.height(12.dp))

                    when (destType) {
                        "telegram" -> {
                            OutlinedTextField(
                                value = tgBotToken,
                                onValueChange = { tgBotToken = it },
                                label = { Text(stringResource(R.string.t_bot_token_f447a0ba)) },
                                modifier = Modifier.fillMaxWidth(),
                                singleLine = true,
                            )
                            Spacer(modifier = Modifier.height(8.dp))
                            OutlinedTextField(
                                value = tgChatId,
                                onValueChange = { tgChatId = it },
                                label = { Text(stringResource(R.string.t_chat_id_23d9584c)) },
                                modifier = Modifier.fillMaxWidth(),
                                singleLine = true,
                            )
                            Spacer(modifier = Modifier.height(8.dp))
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Text(stringResource(R.string.t_silent_aa9330a1))
                                Switch(checked = tgSilent, onCheckedChange = { tgSilent = it })
                            }
                        }
                        "webhook" -> {
                            OutlinedTextField(
                                value = webhookUrl,
                                onValueChange = { webhookUrl = it },
                                label = { Text(stringResource(R.string.t_url_0e2d9b07)) },
                                modifier = Modifier.fillMaxWidth(),
                                singleLine = true,
                            )
                            Spacer(modifier = Modifier.height(8.dp))
                            ExposedDropdownMenuBox(
                                expanded = webhookMethodExpanded,
                                onExpandedChange = { webhookMethodExpanded = it },
                            ) {
                                OutlinedTextField(
                                    value = webhookMethod,
                                    onValueChange = {},
                                    readOnly = true,
                                    label = { Text(stringResource(R.string.t_method_88306943)) },
                                    trailingIcon = { ExposedDropdownMenuDefaults.TrailingIcon(expanded = webhookMethodExpanded) },
                                    modifier = Modifier.fillMaxWidth().menuAnchor(),
                                )
                                ExposedDropdownMenu(
                                    expanded = webhookMethodExpanded,
                                    onDismissRequest = { webhookMethodExpanded = false },
                                ) {
                                    listOf("POST", "PUT").forEach { method ->
                                        DropdownMenuItem(
                                            text = { Text(method) },
                                            onClick = {
                                                webhookMethod = method
                                                webhookMethodExpanded = false
                                            },
                                        )
                                    }
                                }
                            }
                            Spacer(modifier = Modifier.height(8.dp))
                            OutlinedTextField(
                                value = webhookHeaders,
                                onValueChange = { webhookHeaders = it },
                                label = { Text(stringResource(R.string.t_headers_name_value_per_l_ee48972b)) },
                                modifier = Modifier.fillMaxWidth(),
                                minLines = 2,
                                maxLines = 5,
                            )
                        }
                        "sms" -> {
                            OutlinedTextField(
                                value = smsNumber,
                                onValueChange = { smsNumber = it },
                                label = { Text(stringResource(R.string.t_forward_number_63e39916)) },
                                modifier = Modifier.fillMaxWidth(),
                                singleLine = true,
                            )
                        }
                        "ntfy" -> {
                            OutlinedTextField(
                                value = ntfyUrl,
                                onValueChange = { ntfyUrl = it },
                                label = { Text(stringResource(R.string.t_server_url_1d5d1eff)) },
                                modifier = Modifier.fillMaxWidth(),
                                singleLine = true,
                            )
                            Spacer(modifier = Modifier.height(8.dp))
                            OutlinedTextField(
                                value = ntfyTopic,
                                onValueChange = { ntfyTopic = it },
                                label = { Text(stringResource(R.string.t_topic_7e13bd17)) },
                                modifier = Modifier.fillMaxWidth(),
                                singleLine = true,
                            )
                            Spacer(modifier = Modifier.height(8.dp))
                            OutlinedTextField(
                                value = ntfyToken,
                                onValueChange = { ntfyToken = it },
                                label = { Text(stringResource(R.string.t_token_optional_35adcfd2)) },
                                modifier = Modifier.fillMaxWidth(),
                                singleLine = true,
                            )
                        }
                        "discord" -> {
                            OutlinedTextField(
                                value = discordUrl,
                                onValueChange = { discordUrl = it },
                                label = { Text(stringResource(R.string.t_webhook_url_fa7517b6)) },
                                modifier = Modifier.fillMaxWidth(),
                                singleLine = true,
                            )
                        }
                        "slack" -> {
                            OutlinedTextField(
                                value = slackUrl,
                                onValueChange = { slackUrl = it },
                                label = { Text(stringResource(R.string.t_webhook_url_fa7517b6)) },
                                modifier = Modifier.fillMaxWidth(),
                                singleLine = true,
                            )
                        }
                    }
                }
            }

            // Action buttons
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                OutlinedButton(
                    onClick = {
                        val dest = buildDestination()
                        if (dest != null) {
                            viewModel.testDestination(dest)
                        }
                    },
                    enabled = buildDestination() != null && !state.isLoading,
                    modifier = Modifier.weight(1f),
                ) { Text(stringResource(R.string.t_test_640ab2ba)) }

                Button(
                    onClick = {
                        val filter = buildFilter()
                        val dest = buildDestination() ?: return@Button
                        viewModel.createRule(name.trim(), filter, dest)
                        onBack()
                    },
                    enabled = name.isNotBlank() && buildDestination() != null && !state.isLoading,
                    modifier = Modifier.weight(1f),
                ) { Text(stringResource(R.string.t_save_efc007a3)) }
            }
        }
    }
}
