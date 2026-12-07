package com.openu60.feature.router.stk

import com.openu60.R
import androidx.compose.ui.res.stringResource
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.hilt.navigation.compose.hiltViewModel

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun STKScreen(
    onBack: () -> Unit,
    viewModel: STKViewModel = hiltViewModel(),
) {
    val state by viewModel.state.collectAsState()

    LaunchedEffect(viewModel) { viewModel.watchSTK() }

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(stringResource(R.string.t_stk_ussd_6d9895cc)) },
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

            // USSD Section
            Card(modifier = Modifier.fillMaxWidth()) {
                Column(modifier = Modifier.padding(16.dp)) {
                    Text(stringResource(R.string.t_ussd_c3ec7e7e), style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
                    Spacer(modifier = Modifier.height(8.dp))

                    OutlinedTextField(
                        value = state.ussdCode,
                        onValueChange = { viewModel.updateUssdCode(it) },
                        label = { Text(stringResource(R.string.t_ussd_code_e_g_06_e4c47b49)) },
                        modifier = Modifier.fillMaxWidth(),
                        singleLine = true,
                    )
                    Spacer(modifier = Modifier.height(8.dp))
                    Button(
                        onClick = { viewModel.sendUSSD() },
                        enabled = !state.isLoading && state.ussdCode.isNotBlank(),
                        modifier = Modifier.fillMaxWidth(),
                    ) { Text(stringResource(R.string.t_send_ussd_eae3b65a)) }

                    if (state.showUssdResponse) {
                        Spacer(modifier = Modifier.height(12.dp))
                        Card(
                            modifier = Modifier.fillMaxWidth(),
                            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceVariant),
                        ) {
                            Column(modifier = Modifier.padding(12.dp)) {
                                Text(stringResource(R.string.t_response_6e617e4f), fontWeight = FontWeight.Medium)
                                Spacer(modifier = Modifier.height(4.dp))
                                Text(state.ussdResponse.response.ifBlank { state.ussdResponse.rawResponse })

                                if (state.ussdResponse.sessionActive) {
                                    Spacer(modifier = Modifier.height(8.dp))
                                    OutlinedTextField(
                                        value = state.ussdReply,
                                        onValueChange = { viewModel.updateUssdReply(it) },
                                        label = { Text(stringResource(R.string.t_reply_6c2bb735)) },
                                        modifier = Modifier.fillMaxWidth(),
                                        singleLine = true,
                                    )
                                    Spacer(modifier = Modifier.height(8.dp))
                                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                        Button(
                                            onClick = { viewModel.respondUSSD() },
                                            enabled = !state.isLoading && state.ussdReply.isNotBlank(),
                                            modifier = Modifier.weight(1f),
                                        ) { Text(stringResource(R.string.t_reply_6c2bb735)) }
                                        OutlinedButton(
                                            onClick = { viewModel.cancelUSSD() },
                                            enabled = !state.isLoading,
                                            modifier = Modifier.weight(1f),
                                        ) { Text(stringResource(R.string.t_cancel_77dfd213)) }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // STK Section
            if (!state.stkNotSupported) {
                Card(modifier = Modifier.fillMaxWidth()) {
                    Column(modifier = Modifier.padding(16.dp)) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            Text(
                                state.stkMenu.title.ifBlank { "STK Menu" },
                                style = MaterialTheme.typography.titleMedium,
                                fontWeight = FontWeight.Bold,
                            )
                            if (!state.stkRootMenu && state.stkType != "status") {
                                TextButton(enabled = !state.isLoading && !state.stkBusy, onClick = { viewModel.goBackSTK() }) { Text(stringResource(R.string.t_back_b52b36b7)) }
                            }
                        }

                        if (state.isLoading) {
                            Spacer(modifier = Modifier.height(8.dp))
                            LinearProgressIndicator(modifier = Modifier.fillMaxWidth())
                        }

                        Spacer(modifier = Modifier.height(8.dp))
                        if (state.stkReason.isNotEmpty()) {
                            Text(state.stkReason, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        }
                        if (state.stkText.isNotEmpty()) Text(state.stkText)
                        if (state.stkType == "input") {
                            if (state.stkYesNo) {
                                Row {
                                    TextButton(enabled = !state.isLoading && !state.stkBusy,
                                        onClick = { viewModel.respondSTK(true) }) { Text(stringResource(R.string.t_yes_5397e058)) }
                                    TextButton(enabled = !state.isLoading && !state.stkBusy,
                                        onClick = { viewModel.respondSTK(false) }) { Text(stringResource(R.string.t_no_816c52fd)) }
                                }
                            } else {
                                OutlinedTextField(value = state.stkReply,
                                    onValueChange = viewModel::updateStkReply,
                                    label = { Text(stringResource(R.string.t_sim_response_ac5461f8)) },
                                    enabled = !state.isLoading && !state.stkBusy,
                                    visualTransformation = if (state.stkHidden)
                                        androidx.compose.ui.text.input.PasswordVisualTransformation()
                                        else androidx.compose.ui.text.input.VisualTransformation.None,
                                    keyboardOptions = androidx.compose.foundation.text.KeyboardOptions(
                                        keyboardType = if (state.stkDigitsOnly)
                                            androidx.compose.ui.text.input.KeyboardType.Phone
                                            else androidx.compose.ui.text.input.KeyboardType.Text),
                                )
                                Text("Enter ${state.stkMin}–${state.stkMax} characters")
                                TextButton(enabled = !state.isLoading && !state.stkBusy,
                                    onClick = { viewModel.respondSTK() }) { Text(stringResource(R.string.t_send_response_b50d1667)) }
                            }
                        } else if (state.stkType == "display") {
                            TextButton(enabled = !state.isLoading && !state.stkBusy,
                                onClick = { viewModel.respondSTK() }) { Text(stringResource(R.string.t_continue_2e026239)) }
                        }
                        if (!state.stkRootMenu && state.stkType != "status") {
                            TextButton(enabled = !state.isLoading && !state.stkBusy,
                                onClick = { viewModel.cancelSTK() }) { Text(stringResource(R.string.t_end_sim_session_5664cda2)) }
                        }
                        if (state.stkType == "status") {
                            TextButton(enabled = !state.isLoading && !state.stkBusy,
                                onClick = { viewModel.loadSTKMenu() }) { Text(stringResource(R.string.t_reload_sim_menu_bf7141fc)) }
                        }
                        state.stkMenu.items.forEach { item ->
                            Card(
                                modifier = Modifier.fillMaxWidth().padding(vertical = 2.dp),
                                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceVariant),
                                enabled = !state.isLoading && !state.stkBusy,
                                onClick = { viewModel.selectSTKItem(item) },
                            ) {
                                Text(
                                    item.label,
                                    modifier = Modifier.padding(12.dp),
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}
