package com.openu60.feature.stock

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
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.openu60.R
import com.openu60.core.network.AgentClient
import dagger.hilt.android.lifecycle.HiltViewModel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import javax.inject.Inject

@HiltViewModel
class StockToolsViewModel @Inject constructor(private val client: AgentClient) : ViewModel() {
    private val _status = MutableStateFlow("")
    val status = _status.asStateFlow()

    fun run(block: suspend AgentClient.() -> Any?) {
        viewModelScope.launch {
            try {
                client.block()
                _status.value = "Done"
            } catch (e: Exception) {
                val message = e.message.orEmpty()
                _status.value = if (message.contains("Not supported", true) || message.contains("unsupported", true)) {
                    "Not supported on this firmware"
                } else {
                    message.ifBlank { "Not supported on this firmware" }
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun StockToolsScreen(
    section: String,
    onBack: () -> Unit,
    viewModel: StockToolsViewModel = hiltViewModel(),
) {
    val status by viewModel.status.collectAsState()
    var text by remember { mutableStateOf("") }
    var secret by remember { mutableStateOf("") }
    var enabled by remember { mutableStateOf(false) }
    LaunchedEffect(section) { viewModel.run { load(section) } }
    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(titleFor(section)) },
                navigationIcon = { IconButton(onClick = onBack) { Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = null) } },
            )
        },
    ) { padding ->
        Column(
            Modifier.fillMaxSize().padding(padding).verticalScroll(rememberScrollState()).padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(status, style = MaterialTheme.typography.bodyMedium)
            when (section) {
                "wifi" -> {
                    Button(onClick = { viewModel.run { postJSON("/api/wifi/wps", mapOf("action" to "pbc")) } }, Modifier.fillMaxWidth()) { Text("WPS") }
                    Button(onClick = { viewModel.run { postJSON("/api/wifi/channel", mapOf("action" to "optimize")) } }, Modifier.fillMaxWidth()) { Text("Optimize channel") }
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text("NFC", Modifier.weight(1f))
                        Switch(checked = enabled, onCheckedChange = {
                            enabled = it
                            viewModel.run { putJSON("/api/wifi/nfc", mapOf("switch" to if (it) 1 else 0, "flag" to 1)) }
                        })
                    }
                    OutlinedTextField(text, { text = it }, label = { Text("MAC") }, modifier = Modifier.fillMaxWidth())
                    Button(onClick = {
                        viewModel.run {
                            val data = getJSON("/api/wifi/mac-filter")
                            if (data["supported"] == false) error("Not supported on this firmware")
                            if (text.isNotBlank()) putJSON("/api/wifi/mac-filter", mapOf("mode" to "deny", "mac" to text)) else data
                        }
                    }, Modifier.fillMaxWidth()) { Text("MAC filter") }
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text("Mesh", Modifier.weight(1f))
                        Switch(checked = enabled, onCheckedChange = {
                            enabled = it
                            viewModel.run { putJSON("/api/wifi/mesh", mapOf("enabled" to it)) }
                        })
                    }
                }
                "devices" -> {
                    OutlinedTextField(text, { text = it }, label = { Text("Client MAC") }, modifier = Modifier.fillMaxWidth())
                    Button(onClick = { viewModel.run { putJSON("/api/parental", mapOf("action" to "cutoff", "mac" to text, "cutoff" to "off")) } }, Modifier.fillMaxWidth()) { Text("Pause client") }
                    Button(onClick = { viewModel.run { getJSON("/api/parental/devices") } }, Modifier.fillMaxWidth()) { Text("Guarded devices") }
                }
                "internet" -> {
                    OutlinedTextField(text, { text = it }, label = { Text("Host or account") }, modifier = Modifier.fillMaxWidth())
                    OutlinedTextField(secret, { secret = it }, label = { Text("Password") }, visualTransformation = PasswordVisualTransformation(), modifier = Modifier.fillMaxWidth())
                    Button(onClick = { viewModel.run { putJSON("/api/router/ddns", mapOf("enable" to "1", "account" to text, "password" to secret)) } }, Modifier.fillMaxWidth()) { Text("DDNS") }
                    Button(onClick = { viewModel.run { putJSON("/api/router/bind", mapOf("action" to "add", "mac" to text, "ip" to secret)) } }, Modifier.fillMaxWidth()) { Text("Bind MAC to IP") }
                    Button(onClick = { viewModel.run { postJSON("/api/router/diagnose", mapOf("kind" to "ping", "target" to text)) } }, Modifier.fillMaxWidth()) { Text("Ping") }
                    Button(onClick = { viewModel.run { postJSON("/api/router/diagnose", mapOf("kind" to "traceroute", "target" to text)) } }, Modifier.fillMaxWidth()) { Text("Traceroute") }
                    Button(onClick = { viewModel.run { getJSON("/api/router/port-mapping") } }, Modifier.fillMaxWidth()) { Text("Port mapping") }
                }
                else -> {
                    Button(onClick = { viewModel.run { postJSON("/api/device/fota", mapOf("action" to "check")) } }, Modifier.fillMaxWidth()) { Text("Check firmware") }
                    OutlinedTextField(text, { text = it }, label = { Text("Timezone, or current web password") }, modifier = Modifier.fillMaxWidth())
                    Button(onClick = { viewModel.run { putJSON("/api/device/sntp", mapOf("timezone" to text)) } }, Modifier.fillMaxWidth()) { Text("SNTP") }
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text("VoLTE", Modifier.weight(1f))
                        Switch(checked = enabled, onCheckedChange = {
                            enabled = it
                            viewModel.run { putJSON("/api/device/ims", mapOf("enabled" to it)) }
                        })
                    }
                    OutlinedTextField(secret, { secret = it }, label = { Text("New web password") }, visualTransformation = PasswordVisualTransformation(), modifier = Modifier.fillMaxWidth())
                    Button(onClick = { viewModel.run { postJSON("/api/device/web-password", mapOf("user" to "admin", "password_old" to text, "password_new" to secret)) } }, Modifier.fillMaxWidth()) { Text("Web password") }
                    Button(onClick = { viewModel.run { postJSON("/api/device/config", mapOf("action" to "backup")) } }, Modifier.fillMaxWidth()) { Text("Backup config") }
                    Button(onClick = { viewModel.run { postJSON("/api/device/config", mapOf("action" to "restore")) } }, Modifier.fillMaxWidth()) { Text("Restore config") }
                    Button(onClick = { viewModel.run { getJSON("/api/sim/slots") } }, Modifier.fillMaxWidth()) { Text("SIM slots") }
                    Button(onClick = { viewModel.run { getJSON("/api/voip/status") } }, Modifier.fillMaxWidth()) { Text("VoIP") }
                }
            }
        }
    }
}

private suspend fun AgentClient.load(section: String) {
    when (section) {
        "wifi" -> getJSON("/api/wifi/wps")
        "devices" -> getJSON("/api/parental/devices")
        "internet" -> getJSON("/api/router/ddns")
        else -> getJSON("/api/device/fota")
    }
}

@Composable
private fun titleFor(section: String): String = when (section) {
    "wifi" -> stringResource(R.string.topic_wifi)
    "devices" -> stringResource(R.string.topic_devices)
    "internet" -> stringResource(R.string.topic_internet)
    else -> stringResource(R.string.topic_system)
}
