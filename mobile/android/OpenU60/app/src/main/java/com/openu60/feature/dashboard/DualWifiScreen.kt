package com.openu60.feature.dashboard

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.hilt.navigation.compose.hiltViewModel
import com.openu60.R
import com.openu60.core.format.DisplayFormat

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DualWifiScreen(
    onBack: () -> Unit,
    viewModel: DashboardViewModel = hiltViewModel(),
) {
    val splitEnabled by viewModel.splitEnabled.collectAsState()
    val vpnSsid by viewModel.vpnSsid.collectAsState()
    val directSsid by viewModel.directSsid.collectAsState()
    val vpnBand by viewModel.vpnBand.collectAsState()
    val directBand by viewModel.directBand.collectAsState()
    val splitMessage by viewModel.splitMessage.collectAsState()
    var enabled by remember(splitEnabled) { mutableStateOf(splitEnabled) }
    var vpnName by remember(vpnSsid) { mutableStateOf(vpnSsid) }
    var directName by remember(directSsid) { mutableStateOf(directSsid) }
    var vpnKey by remember { mutableStateOf("") }
    var directKey by remember { mutableStateOf("") }
    var vpnBandChoice by remember(vpnBand) { mutableStateOf(vpnBand) }
    var directBandChoice by remember(directBand) { mutableStateOf(directBand) }

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(stringResource(R.string.two_wifi)) },
                navigationIcon = {
                    IconButton(onClick = onBack) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = stringResource(R.string.t_cancel_77dfd213))
                    }
                },
            )
        },
    ) { padding ->
        DualWifiForm(
            enabled = enabled,
            onEnabled = { enabled = it },
            vpnName = vpnName,
            onVpnName = { vpnName = it },
            directName = directName,
            onDirectName = { directName = it },
            vpnKey = vpnKey,
            onVpnKey = { vpnKey = it },
            directKey = directKey,
            onDirectKey = { directKey = it },
            vpnBand = vpnBandChoice,
            onVpnBand = { vpnBandChoice = it },
            directBand = directBandChoice,
            onDirectBand = { directBandChoice = it },
            message = splitMessage,
            onSave = {
                viewModel.saveSplit(enabled, vpnName, directName, vpnKey, directKey, vpnBandChoice, directBandChoice)
            },
            modifier = Modifier
                .fillMaxSize()
                .padding(padding)
                .verticalScroll(rememberScrollState())
                .padding(16.dp),
        )
    }
}

@Composable
fun DualWifiForm(
    enabled: Boolean,
    onEnabled: (Boolean) -> Unit,
    vpnName: String,
    onVpnName: (String) -> Unit,
    directName: String,
    onDirectName: (String) -> Unit,
    vpnKey: String,
    onVpnKey: (String) -> Unit,
    directKey: String,
    onDirectKey: (String) -> Unit,
    vpnBand: String,
    onVpnBand: (String) -> Unit,
    directBand: String,
    onDirectBand: (String) -> Unit,
    message: String?,
    onSave: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(modifier, verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Text(stringResource(R.string.dual_wifi_lead))
            Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.fillMaxWidth()) {
                Text(stringResource(R.string.two_wifi), modifier = Modifier.weight(1f), fontWeight = FontWeight.Bold)
                Switch(checked = enabled, onCheckedChange = onEnabled)
            }
            Text(DisplayFormat.ltr(vpnName.ifBlank { "—" }), fontWeight = FontWeight.Bold)
            CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
                OutlinedTextField(
                    value = vpnName,
                    onValueChange = onVpnName,
                    label = { Text(stringResource(R.string.vpn_network)) },
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                )
            }
            BandChoice(vpnBand, onVpnBand)
            CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
                OutlinedTextField(
                    value = vpnKey,
                    onValueChange = onVpnKey,
                    label = { Text(stringResource(R.string.vpn_password)) },
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                )
            }
            Text(DisplayFormat.ltr(directName.ifBlank { "—" }), fontWeight = FontWeight.Bold)
            CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
                OutlinedTextField(
                    value = directName,
                    onValueChange = onDirectName,
                    label = { Text(stringResource(R.string.direct_network)) },
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                )
            }
            BandChoice(directBand, onDirectBand)
            CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
                OutlinedTextField(
                    value = directKey,
                    onValueChange = onDirectKey,
                    label = { Text(stringResource(R.string.direct_password)) },
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                )
            }
            Button(
                onClick = onSave,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text(stringResource(R.string.t_save_efc007a3))
            }
            if (message != null) Text(message)
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun BandChoice(selected: String, onSelect: (String) -> Unit) {
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        listOf("both" to "2.4 + 5", "2g" to "2.4 GHz", "5g" to "5 GHz").forEach { (id, label) ->
            FilterChip(selected = selected == id, onClick = { onSelect(id) }, label = { Text(DisplayFormat.ltr(label)) })
        }
    }
}
