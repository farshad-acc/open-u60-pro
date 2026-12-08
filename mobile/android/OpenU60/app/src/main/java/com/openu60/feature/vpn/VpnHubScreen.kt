package com.openu60.feature.vpn

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.Button
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.hilt.navigation.compose.hiltViewModel
import com.openu60.R

private val firmwareTunnels = setOf("l2tp", "pptp", "gre", "ipsec", "l2tpv3")

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun VpnHubScreen(
    onBack: () -> Unit,
    onOpenWireGuard: () -> Unit,
    onOpenXray: () -> Unit,
    onOpenSplit: () -> Unit,
    viewModel: VpnHubViewModel = hiltViewModel(),
) {
    val choices by viewModel.choices.collectAsState()
    val message by viewModel.message.collectAsState()
    LaunchedEffect(Unit) { viewModel.refresh() }
    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(stringResource(R.string.topic_vpn)) },
                navigationIcon = {
                    IconButton(onClick = onBack) { Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = null) }
                },
            )
        },
    ) { padding ->
        Column(
            modifier = Modifier.fillMaxSize().padding(padding).verticalScroll(rememberScrollState()).padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text("WireGuard, V2Ray, and the firmware L2TP, PPTP, GRE, IPsec, and L2TPv3 clients. Subscription and kill switch are not on this firmware.", style = MaterialTheme.typography.bodyMedium)
            var server by remember { mutableStateOf("") }
            var user by remember { mutableStateOf("") }
            var password by remember { mutableStateOf("") }
            OutlinedTextField(server, { server = it }, label = { Text("Server") }, modifier = Modifier.fillMaxWidth())
            OutlinedTextField(user, { user = it }, label = { Text("Username") }, modifier = Modifier.fillMaxWidth())
            OutlinedTextField(password, { password = it }, label = { Text("Password") }, visualTransformation = PasswordVisualTransformation(), modifier = Modifier.fillMaxWidth())
            choices.forEach { choice ->
                val id = choice["id"] as? String ?: return@forEach
                val name = choice["name"] as? String ?: id
                val supported = choice["supported"] != false
                val on = choice["enabled"] == true || choice["active"] == true
                ListItem(
                    headlineContent = { Text(name) },
                    supportingContent = {
                        Text(if (!supported) stringResource(R.string.t_not_supported_on_this_fi_88a14386) else if (on) "On" else "Off")
                    },
                )
                if (supported) {
                    Button(onClick = {
                        if (id in firmwareTunnels && server.isNotBlank()) {
                            viewModel.saveFirmware(id, server, user, password)
                        } else {
                            viewModel.select(id)
                        }
                    }, modifier = Modifier.fillMaxWidth()) { Text(if (on) "On" else "Use") }
                }
            }
            Button(onClick = { viewModel.select("off") }, modifier = Modifier.fillMaxWidth()) { Text(stringResource(R.string.vpn_off)) }
            Button(onClick = onOpenWireGuard, modifier = Modifier.fillMaxWidth()) { Text(stringResource(R.string.t_wireguard_5edc9fed)) }
            Button(onClick = onOpenXray, modifier = Modifier.fillMaxWidth()) { Text(stringResource(R.string.t_v2ray_xray_6b81ee5e)) }
            Button(onClick = onOpenSplit, modifier = Modifier.fillMaxWidth()) { Text(stringResource(R.string.two_wifi)) }
            if (message != null) Text(message!!, color = MaterialTheme.colorScheme.error)
        }
    }
}
