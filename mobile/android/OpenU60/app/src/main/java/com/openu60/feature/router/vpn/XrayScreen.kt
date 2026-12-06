package com.openu60.feature.router.vpn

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
fun XrayScreen(
    onBack: () -> Unit,
    viewModel: XrayViewModel = hiltViewModel(),
) {
    val state by viewModel.state.collectAsState()
    LaunchedEffect(Unit) { viewModel.refresh() }

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text("V2Ray / Xray") },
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
                state.message?.let { StatusCard(it, state.messageIsError) }
                Card(modifier = Modifier.fillMaxWidth()) {
                    Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        Text("Proxy", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
                        Text(when {
                            state.running -> "Running"
                            state.enabled -> "Enabled, not running"
                            else -> "Off"
                        })
                        if (state.protocol.isNotBlank()) {
                            Text("${state.protocol} ${state.endpoint}".trim(), style = MaterialTheme.typography.bodySmall)
                        }
                        if (state.remark.isNotBlank()) {
                            Text(state.remark, style = MaterialTheme.typography.bodySmall)
                        }
                        Text(
                            "xray-core: ${state.binary ?: "not installed"}",
                            style = MaterialTheme.typography.bodySmall,
                        )
                        state.lastError?.let {
                            Text(it, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall)
                        }
                    }
                }
                OutlinedTextField(
                    value = state.draft,
                    onValueChange = viewModel::updateDraft,
                    modifier = Modifier.fillMaxWidth().height(180.dp),
                    label = { Text("Share link or Xray JSON") },
                    placeholder = { Text("vless://…  vmess://…  trojan://…  ss://…  or {\"outbounds\":…}") },
                )
                Button(
                    onClick = { viewModel.importConfig() },
                    enabled = !state.isLoading && state.draft.isNotBlank(),
                    modifier = Modifier.fillMaxWidth(),
                ) { Text("Import") }
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
                    Button(
                        onClick = { viewModel.setEnabled(true) },
                        enabled = !state.isLoading,
                        modifier = Modifier.weight(1f),
                    ) { Text("Enable") }
                    OutlinedButton(
                        onClick = { viewModel.setEnabled(false) },
                        enabled = !state.isLoading,
                        modifier = Modifier.weight(1f),
                    ) { Text("Disable") }
                }
                Text(
                    "Paste a VLESS, VMess, Trojan or Shadowsocks link. The router runs xray-core and redirects LAN TCP. Private addresses, including carrier DNS, stay on the WAN. Place the aarch64 binary at /data/local/bin/xray. This is not the ALG passthrough page.",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
    }
}
