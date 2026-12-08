package com.openu60.feature.link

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
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.openu60.R
import com.openu60.core.format.DisplayFormat
import com.openu60.core.network.AgentClient
import dagger.hilt.android.lifecycle.HiltViewModel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import javax.inject.Inject

@HiltViewModel
class LinkSuiteViewModel @Inject constructor(private val client: AgentClient) : ViewModel() {
    private val _status = MutableStateFlow("…")
    val status = _status.asStateFlow()

    fun refresh() {
        viewModelScope.launch {
            _status.value = runCatching { client.getJSON("/api/link/status").toString() }
                .getOrElse { it.message ?: "error" }
        }
    }

    fun checkHealth() = post("/api/link/health/check")
    fun dnsTest() = post("/api/link/dns-test")
    fun race() = post("/api/link/race", mapOf("operator" to "unknown"))
    fun rotate() = post("/api/link/rotate")
    fun iran() = post("/api/link/iran")
    fun saveHome(kind: String) {
        viewModelScope.launch {
            runCatching { client.putJSON("/api/link/home", mapOf("kind" to kind, "port" to 51820)) }
            refresh()
        }
    }

    fun saveDevice(mac: String, mode: String) {
        viewModelScope.launch {
            runCatching {
                client.putJSON("/api/link/devices", mapOf("rules" to listOf(mapOf("mac" to mac, "mode" to mode))))
            }
            refresh()
        }
    }

    private fun post(path: String, body: Map<String, Any?> = emptyMap()) {
        viewModelScope.launch {
            _status.value = runCatching { client.postJSON(path, body).toString() }.getOrElse { it.message ?: "error" }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun LinkSuiteScreen(onBack: () -> Unit, onWizard: () -> Unit, viewModel: LinkSuiteViewModel = hiltViewModel()) {
    val status by viewModel.status.collectAsState()
    androidx.compose.runtime.LaunchedEffect(Unit) { viewModel.refresh() }
    Scaffold(
        topBar = {
            androidx.compose.material3.TopAppBar(
                title = { Text(stringResource(R.string.link_title)) },
                navigationIcon = {
                    IconButton(onClick = onBack) { Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = null) }
                },
            )
        },
    ) { padding ->
        LinkSuiteBody(
            status = status,
            onHealth = viewModel::checkHealth,
            onDns = viewModel::dnsTest,
            onRace = viewModel::race,
            onRotate = viewModel::rotate,
            onIran = viewModel::iran,
            onHome = { viewModel.saveHome("wireguard") },
            onWizard = onWizard,
            modifier = Modifier.padding(padding),
        )
    }
}

@Composable
fun LinkSuiteBody(
    status: String,
    onHealth: () -> Unit,
    onDns: () -> Unit,
    onRace: () -> Unit,
    onRotate: () -> Unit,
    onIran: () -> Unit,
    onHome: () -> Unit,
    onWizard: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text(DisplayFormat.ltr(status.take(280)), fontWeight = FontWeight.Medium)
        Button(onClick = onHealth, modifier = Modifier.fillMaxWidth()) { Text(stringResource(R.string.link_health)) }
        Button(onClick = onDns, modifier = Modifier.fillMaxWidth()) { Text(stringResource(R.string.link_dns)) }
        Button(onClick = onRace, modifier = Modifier.fillMaxWidth()) { Text(stringResource(R.string.link_race)) }
        Button(onClick = onRotate, modifier = Modifier.fillMaxWidth()) { Text(stringResource(R.string.link_rotate)) }
        Button(onClick = onHome, modifier = Modifier.fillMaxWidth()) { Text(stringResource(R.string.link_home)) }
        Button(onClick = onIran, modifier = Modifier.fillMaxWidth()) { Text(stringResource(R.string.link_iran)) }
        Button(onClick = onWizard, modifier = Modifier.fillMaxWidth()) { Text(stringResource(R.string.link_wizard)) }
        Text(stringResource(R.string.link_devices))
        Text(stringResource(R.string.link_sta))
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TunnelWizardScreen(onBack: () -> Unit, onDone: () -> Unit) {
    var step by remember { mutableIntStateOf(0) }
    var endpoint by remember { mutableStateOf("109.125.160.214") }
    Scaffold(
        topBar = {
            androidx.compose.material3.TopAppBar(
                title = { Text(stringResource(R.string.link_wizard)) },
                navigationIcon = {
                    IconButton(onClick = onBack) { Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = null) }
                },
            )
        },
    ) { padding ->
        TunnelWizardBody(
            step = step,
            endpoint = endpoint,
            onEndpoint = { endpoint = it },
            onNext = { if (step < 2) step++ else onDone() },
            modifier = Modifier.padding(padding),
        )
    }
}

@Composable
fun TunnelWizardBody(
    step: Int,
    endpoint: String,
    onEndpoint: (String) -> Unit,
    onNext: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val title = when (step) {
        0 -> stringResource(R.string.wizard_step_protocol)
        1 -> stringResource(R.string.wizard_step_endpoint)
        else -> stringResource(R.string.wizard_step_save)
    }
    Column(modifier.fillMaxSize().padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Text(title, fontWeight = FontWeight.Bold)
        if (step == 0) {
            Text("WireGuard")
            Text("AmneziaWG")
            Text("VLESS")
        }
        if (step == 1) {
            CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
                OutlinedTextField(
                    value = endpoint,
                    onValueChange = onEndpoint,
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                )
            }
        }
        if (step == 2) {
            Text(DisplayFormat.ltr(endpoint))
            Text(stringResource(R.string.link_home))
        }
        Button(onClick = onNext, modifier = Modifier.fillMaxWidth()) { Text(stringResource(R.string.t_ok_9ce3bd42)) }
    }
}
