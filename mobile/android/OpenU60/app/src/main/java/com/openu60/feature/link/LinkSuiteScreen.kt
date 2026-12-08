package com.openu60.feature.link

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.graphics.Color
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
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBarDefaults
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
import androidx.compose.ui.text.input.PasswordVisualTransformation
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
    private val _cards = MutableStateFlow(LinkCards())
    val cards = _cards.asStateFlow()

    fun refresh() {
        viewModelScope.launch {
            runCatching { client.getJSON("/api/link/status") }.onSuccess { data ->
                val endpoints = (data["endpoints"] as? List<*>)?.map { it.toString() }.orEmpty()
                _cards.value = LinkCards(
                    health = if (data["health_ok"] == true) "204" else (data["health_code"]?.toString() ?: "—"),
                    checked = data["health_at"]?.toString() ?: "—",
                    dns = rowLines(data["dns_rows"]),
                    race = raceLines(data["race_results"]),
                    endpoints = endpoints,
                    active = (data["endpoint_index"] as? Number)?.toInt() ?: 0,
                    iran = data["iran_updated"]?.toString() ?: "—",
                    devices = deviceRules(data["devices"]),
                )
            }
        }
    }

    fun checkHealth() = post("/api/link/health/check")
    fun dnsTest() = post("/api/link/dns-test")
    fun race() = post("/api/link/race", mapOf("operator" to "unknown"))
    fun rotate() = post("/api/link/rotate")
    fun iran() = post("/api/link/iran")
    fun saveHome(kind: String) {
        viewModelScope.launch {
            runCatching {
                client.putJSON(
                    "/api/link/home",
                    mapOf("kind" to kind, "port" to 51820, "endpoint" to "109.125.160.214"),
                )
            }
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

    private fun rowLines(value: Any?): List<String> {
        val rows = value as? List<*> ?: return emptyList()
        return rows.mapNotNull { item ->
            val map = item as? Map<*, *> ?: return@mapNotNull null
            "${map["name"]}  tunnel ${map["tunnel"]}  carrier ${map["carrier"]}"
        }
    }

    private fun raceLines(value: Any?): List<String> {
        val rows = value as? List<*> ?: return emptyList()
        return rows.mapNotNull { item ->
            val map = item as? Map<*, *> ?: return@mapNotNull null
            val ms = map["ms"]?.toString() ?: "—"
            "${map["kind"]}  $ms ms"
        }
    }

    private fun deviceRules(value: Any?): List<DeviceRule> {
        val rows = value as? List<*> ?: return emptyList()
        return rows.mapNotNull { item ->
            val map = item as? Map<*, *> ?: return@mapNotNull null
            val mac = map["mac"]?.toString() ?: return@mapNotNull null
            DeviceRule(map["name"]?.toString().orEmpty(), mac, map["mode"]?.toString() ?: "direct")
        }
    }

    private fun post(path: String, body: Map<String, Any?> = emptyMap()) {
        viewModelScope.launch {
            runCatching { client.postJSON(path, body) }
            refresh()
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun LinkSuiteScreen(onBack: () -> Unit, onWizard: () -> Unit, viewModel: LinkSuiteViewModel = hiltViewModel()) {
    val cards by viewModel.cards.collectAsState()
    androidx.compose.runtime.LaunchedEffect(Unit) { viewModel.refresh() }
    Scaffold(
        topBar = {
            androidx.compose.material3.TopAppBar(
                title = { Text(stringResource(R.string.link_title), color = LinkText) },
                navigationIcon = {
                    IconButton(onClick = onBack) { Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = null, tint = LinkText) }
                },
                colors = TopAppBarDefaults.topAppBarColors(containerColor = LinkBg),
            )
        },
        containerColor = LinkBg,
    ) { padding ->
        Column(
            Modifier
                .padding(padding)
                .fillMaxSize()
                .background(LinkBg)
                .verticalScroll(rememberScrollState()),
        ) {
            LinkSuiteBody(
                cards = cards,
                onHealth = viewModel::checkHealth,
                onDns = viewModel::dnsTest,
                onRace = viewModel::race,
                onRotate = viewModel::rotate,
                onIran = viewModel::iran,
                onHome = { viewModel.saveHome("wireguard") },
                onWizard = onWizard,
                onDevice = viewModel::saveDevice,
            )
        }
    }
}

data class LinkCards(
    val health: String = "—",
    val checked: String = "—",
    val dns: List<String> = emptyList(),
    val race: List<String> = emptyList(),
    val endpoints: List<String> = emptyList(),
    val active: Int = 0,
    val iran: String = "—",
    val devices: List<DeviceRule> = emptyList(),
)

@Composable
private fun DnsLine(raw: String) {
    val match = Regex("""^(\S+)\s+tunnel\s+(\S+)\s+carrier\s+(\S+)$""").find(raw.trim())
    if (match == null) {
        LtrLine(raw)
        return
    }
    val (name, tunnelIp, carrierIp) = match.destructured
    LtrLine(name)
    LinkText("${stringResource(R.string.dns_via_tunnel)}  ${DisplayFormat.ltr(tunnelIp)}")
    LinkText("${stringResource(R.string.dns_via_carrier)}  ${DisplayFormat.ltr(carrierIp)}")
}

@Composable
fun LinkSuiteBody(
    cards: LinkCards,
    onHealth: () -> Unit,
    onDns: () -> Unit,
    onRace: () -> Unit,
    onRotate: () -> Unit,
    onIran: () -> Unit,
    onHome: () -> Unit,
    onWizard: () -> Unit,
    onDevice: (String, String) -> Unit = { _, _ -> },
    modifier: Modifier = Modifier,
) {
    Column(
        modifier.padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        LinkCard(stringResource(R.string.link_health)) {
            if (cards.health == "204") {
                LinkText(stringResource(R.string.link_health_ok))
                LinkText(DisplayFormat.ltr(cards.health), muted = true)
            } else {
                LtrLine(cards.health)
            }
            LinkText(cards.checked, muted = true)
            LinkButton(stringResource(R.string.link_health), onHealth)
        }
        LinkCard(stringResource(R.string.link_dns)) {
            if (cards.dns.isEmpty()) LinkText("—", muted = true)
            cards.dns.forEach { DnsLine(it) }
            LinkButton(stringResource(R.string.link_dns), onDns)
        }
        LinkCard(stringResource(R.string.link_race)) {
            if (cards.race.isEmpty()) LinkText("—", muted = true)
            val unit = stringResource(R.string.race_ms)
            cards.race.forEach { line ->
                LinkText(line.replace("wireguard", stringResource(R.string.dashboard_wireguard)).replace(" ms", " $unit"))
            }
            LinkButton(stringResource(R.string.link_race), onRace)
        }
        LinkCard(stringResource(R.string.link_rotate)) {
            cards.endpoints.forEachIndexed { index, endpoint ->
                LtrLine(if (index == cards.active) "● $endpoint" else endpoint)
            }
            LinkButton(stringResource(R.string.link_rotate), onRotate)
        }
        LinkCard(stringResource(R.string.link_home)) {
            LtrLine("109.125.160.214")
            LinkButton(stringResource(R.string.link_home), onHome)
            LinkButton(stringResource(R.string.link_wizard), onWizard)
        }
        LinkCard(stringResource(R.string.link_iran)) {
            LtrLine(cards.iran)
            LinkButton(stringResource(R.string.link_iran), onIran)
        }
        LinkCard(stringResource(R.string.link_devices)) {
            if (cards.devices.isEmpty()) LinkText("—", muted = true)
            cards.devices.forEach { rule ->
                LinkText(rule.name.ifBlank { rule.mac })
                LtrLine(rule.mac)
                ChoiceRow(listOf("direct", "tunnel", "blocked"), rule.mode, labels = modeLabels()) {
                    onDevice(rule.mac, it)
                }
            }
        }
    }
}

@HiltViewModel
class TunnelWizardViewModel @Inject constructor(private val client: AgentClient) : ViewModel() {
    fun saveAndTest(kind: String, endpoint: String, privateKey: String, peerKey: String, onResult: (String) -> Unit) {
        viewModelScope.launch {
            val saved = runCatching {
                client.putJSON(
                    "/api/link/home",
                    mapOf(
                        "kind" to kind,
                        "endpoint" to endpoint,
                        "port" to 51820,
                        "private_key" to privateKey,
                        "public_key" to peerKey,
                    ),
                )
            }
            if (saved.isFailure) {
                onResult("—")
                return@launch
            }
            val check = runCatching { client.postJSON("/api/link/health/check", emptyMap()) }.getOrNull()
            val code = check?.get("health_code")?.toString() ?: "—"
            val note = check?.get("health_note")?.toString().orEmpty()
            onResult(listOf(code, note).filter { it.isNotBlank() }.joinToString(" · "))
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TunnelWizardScreen(
    onBack: () -> Unit,
    @Suppress("UNUSED_PARAMETER") onDone: () -> Unit,
    viewModel: TunnelWizardViewModel = hiltViewModel(),
) {
    var step by remember { mutableIntStateOf(0) }
    var protocol by remember { mutableStateOf("wireguard") }
    var endpoint by remember { mutableStateOf("109.125.160.214") }
    var privateKey by remember { mutableStateOf("") }
    var peerKey by remember { mutableStateOf("") }
    var result by remember { mutableStateOf("—") }
    Scaffold(
        containerColor = LinkBg,
        topBar = {
            androidx.compose.material3.TopAppBar(
                title = { Text(stringResource(R.string.link_wizard), color = LinkText) },
                navigationIcon = {
                    IconButton(onClick = onBack) { Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = null, tint = LinkText) }
                },
                colors = TopAppBarDefaults.topAppBarColors(containerColor = LinkBg),
            )
        },
    ) { padding ->
        TunnelWizardBody(
            step = step,
            protocol = protocol,
            endpoint = endpoint,
            privateKey = privateKey,
            peerKey = peerKey,
            result = result,
            onProtocol = { protocol = it },
            onEndpoint = { endpoint = it },
            onPrivateKey = { privateKey = it },
            onPeerKey = { peerKey = it },
            onBack = { if (step > 0) step-- },
            onNext = {
                if (step < 2) {
                    step++
                } else {
                    viewModel.saveAndTest(protocol, endpoint, privateKey, peerKey) { result = it }
                }
            },
            modifier = Modifier.padding(padding),
        )
    }
}

@Composable
fun TunnelWizardBody(
    step: Int,
    protocol: String,
    endpoint: String,
    privateKey: String,
    peerKey: String,
    result: String,
    onProtocol: (String) -> Unit,
    onEndpoint: (String) -> Unit,
    onPrivateKey: (String) -> Unit,
    onPeerKey: (String) -> Unit,
    onBack: () -> Unit,
    onNext: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val title = when (step) {
        0 -> stringResource(R.string.wizard_step_protocol)
        1 -> stringResource(R.string.wizard_step_endpoint)
        else -> stringResource(R.string.wizard_step_save)
    }
    val fieldColors = OutlinedTextFieldDefaults.colors(
        focusedTextColor = LinkText,
        unfocusedTextColor = LinkText,
        focusedBorderColor = LinkCyan,
        unfocusedBorderColor = LinkMuted,
        cursorColor = LinkCyan,
        focusedLabelColor = LinkMuted,
        unfocusedLabelColor = LinkMuted,
    )
    Column(modifier.fillMaxSize().background(LinkBg).padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            listOf(0, 1, 2).forEach { index ->
                Text(
                    "${index + 1}",
                    color = if (index == step) Color(0xFF04221C) else LinkText,
                    fontWeight = FontWeight.Bold,
                    modifier = Modifier
                        .background(if (index == step) LinkCyan else LinkCard, RoundedCornerShape(12.dp))
                        .padding(horizontal = 14.dp, vertical = 8.dp),
                )
            }
        }
        LinkText(title)
        if (step == 0) {
            ChoiceRow(
                listOf("wireguard", "amneziawg", "vless"),
                protocol,
                labels = mapOf("wireguard" to stringResource(R.string.dashboard_wireguard)),
                onSelect = onProtocol,
            )
        }
        if (step == 1) {
            CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
                OutlinedTextField(
                    value = endpoint,
                    onValueChange = onEndpoint,
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                    label = { Text(stringResource(R.string.wizard_step_endpoint), color = LinkMuted) },
                    textStyle = androidx.compose.ui.text.TextStyle(color = LinkText),
                    colors = fieldColors,
                )
                OutlinedTextField(
                    value = privateKey,
                    onValueChange = onPrivateKey,
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                    visualTransformation = PasswordVisualTransformation(),
                    label = { Text(stringResource(R.string.wizard_private), color = LinkMuted) },
                    textStyle = androidx.compose.ui.text.TextStyle(color = LinkText),
                    colors = fieldColors,
                )
                OutlinedTextField(
                    value = peerKey,
                    onValueChange = onPeerKey,
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                    visualTransformation = PasswordVisualTransformation(),
                    label = { Text(stringResource(R.string.wizard_peer), color = LinkMuted) },
                    textStyle = androidx.compose.ui.text.TextStyle(color = LinkText),
                    colors = fieldColors,
                )
            }
        }
        if (step == 2) {
            LtrLine(endpoint)
            LinkText(protocol)
            LinkText(result)
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            if (step > 0) LinkButton(stringResource(R.string.t_back_b52b36b7), onBack, Modifier.weight(1f))
            LinkButton(
                if (step < 2) stringResource(R.string.link_next) else stringResource(R.string.link_save),
                onNext,
                Modifier.weight(1f),
            )
        }
    }
}
