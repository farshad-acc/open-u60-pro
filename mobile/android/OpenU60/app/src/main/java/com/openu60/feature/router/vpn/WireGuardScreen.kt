package com.openu60.feature.router.vpn

import com.openu60.R
import androidx.compose.ui.res.stringResource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.hilt.navigation.compose.hiltViewModel

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun WireGuardScreen(
    onBack: () -> Unit,
    viewModel: WireGuardViewModel = hiltViewModel(),
) {
    val state by viewModel.state.collectAsState()
    LaunchedEffect(Unit) { viewModel.refresh() }

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(stringResource(R.string.t_wireguard_5edc9fed)) },
                navigationIcon = {
                    IconButton(onClick = onBack) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Back")
                    }
                },
            )
        },
    ) { padding ->
        PullToRefreshBox(
            isRefreshing = state.isLoading,
            onRefresh = { viewModel.refresh() },
            modifier = Modifier.fillMaxSize().padding(padding),
        ) {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .verticalScroll(rememberScrollState())
                    .padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                state.message?.let { message ->
                    StatusCard(message, state.messageIsError)
                }
                Card(modifier = Modifier.fillMaxWidth()) {
                    Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        Text(stringResource(R.string.t_tunnel_6477fa50), style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
                        Text(if (state.active) "Active" else if (state.enabled) "Enabled, not up" else "Off")
                        Text("DNS applied: ${if (state.dnsApplied) "yes" else "no"}", style = MaterialTheme.typography.bodySmall)
                        state.dnsNote?.let { Text(it, style = MaterialTheme.typography.bodySmall) }
                        if (state.endpoint.isNotBlank()) {
                            Text("Endpoint: ${state.endpoint}", style = MaterialTheme.typography.bodySmall)
                        }
                        if (state.resolved.isNotBlank()) {
                            Text("Resolved: ${state.resolved}", style = MaterialTheme.typography.bodySmall)
                        }
                        state.lastError?.let {
                            Text(it, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall)
                        }
                    }
                }
                OutlinedTextField(
                    value = state.draft,
                    onValueChange = viewModel::updateDraft,
                    modifier = Modifier.fillMaxWidth().height(180.dp),
                    label = { Text(stringResource(R.string.t_wireguard_config_ec8c2e1c)) },
                    placeholder = { Text("[Interface]\nPrivateKey = …\n\n[Peer]\nEndpoint = …") },
                )
                Button(
                    onClick = { viewModel.importConfig() },
                    enabled = !state.isLoading && state.draft.isNotBlank(),
                    modifier = Modifier.fillMaxWidth(),
                ) { Text(stringResource(R.string.t_import_d6fbc9d2)) }
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
                    Button(
                        onClick = { viewModel.setEnabled(true) },
                        enabled = !state.isLoading,
                        modifier = Modifier.weight(1f),
                    ) { Text(stringResource(R.string.t_enable_20063ad9)) }
                    OutlinedButton(
                        onClick = { viewModel.setEnabled(false) },
                        enabled = !state.isLoading,
                        modifier = Modifier.weight(1f),
                    ) { Text(stringResource(R.string.t_disable_9a7d4e06)) }
                }
                Text(stringResource(R.string.t_the_router_keeps_carrier_c7609dc2),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
    }
}

@Composable
internal fun StatusCard(message: String, isError: Boolean) {
    Card(
        colors = CardDefaults.cardColors(
            containerColor = if (isError) MaterialTheme.colorScheme.errorContainer
            else MaterialTheme.colorScheme.primaryContainer,
        ),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Text(
            message,
            modifier = Modifier.padding(16.dp),
            color = if (isError) MaterialTheme.colorScheme.onErrorContainer
            else MaterialTheme.colorScheme.onPrimaryContainer,
        )
    }
}
