package com.openu60.feature.dashboard

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.hilt.navigation.compose.hiltViewModel
import com.openu60.R
import com.openu60.core.network.AuthState

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DashboardScreen(
    onNavigateToSignal: () -> Unit,
    onNavigateToLogin: () -> Unit,
    onOpenDualWifi: () -> Unit = {},
    viewModel: DashboardViewModel = hiltViewModel(),
) {
    val authState by viewModel.authState.collectAsState()
    val isRefreshing by viewModel.isRefreshing.collectAsState()
    val error by viewModel.error.collectAsState()
    val nrSignal by viewModel.nrSignal.collectAsState()
    val lteSignal by viewModel.lteSignal.collectAsState()
    val operatorInfo by viewModel.operatorInfo.collectAsState()
    val battery by viewModel.battery.collectAsState()
    val thermal by viewModel.thermal.collectAsState()
    val speed by viewModel.speed.collectAsState()
    val trafficStats by viewModel.trafficStats.collectAsState()
    val wanIPv4 by viewModel.wanIPv4.collectAsState()
    val wifiStatus by viewModel.wifiStatus.collectAsState()
    val systemInfo by viewModel.systemInfo.collectAsState()
    val connectedDevices by viewModel.connectedDevices.collectAsState()
    val isAirplaneMode by viewModel.isAirplaneMode.collectAsState()
    val isMobileDataOff by viewModel.isMobileDataOff.collectAsState()
    val simPinRequired by viewModel.simPinRequired.collectAsState()
    val simPukRequired by viewModel.simPukRequired.collectAsState()
    val splitEnabled by viewModel.splitEnabled.collectAsState()
    val vpnSsid by viewModel.vpnSsid.collectAsState()
    val directSsid by viewModel.directSsid.collectAsState()
    val vpnChoices by viewModel.vpnChoices.collectAsState()
    val lastUpdated by viewModel.lastUpdated.collectAsState()
    var tick by remember { mutableIntStateOf(0) }
    LaunchedEffect(lastUpdated) {
        while (true) {
            kotlinx.coroutines.delay(1000)
            tick++
        }
    }
    val ago = if (lastUpdated == 0L) "—" else ((System.currentTimeMillis() - lastUpdated) / 1000).toString()
    val rsrp = nrSignal.rsrp ?: lteSignal.rsrp
    val tunnelUp = vpnChoices.any { it["enabled"] == true || it["active"] == true }
    val statusLine = when {
        !tunnelUp -> stringResource(R.string.dash_status_off)
        rsrp != null && rsrp < -110 -> stringResource(R.string.dash_status_weak)
        else -> stringResource(R.string.dash_status_ok)
    }
    val updatedLabel = stringResource(R.string.dash_updated, ago) + if (tick < 0) "" else ""

    if (authState != AuthState.LOGGED_IN) {
        Box(
            modifier = Modifier.fillMaxSize(),
            contentAlignment = Alignment.Center,
        ) {
            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                Icon(
                    Icons.Default.Router,
                    contentDescription = null,
                    modifier = Modifier.size(64.dp),
                    tint = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Spacer(modifier = Modifier.height(16.dp))
                Text(stringResource(R.string.status_not_connected), style = MaterialTheme.typography.titleMedium)
                Spacer(modifier = Modifier.height(8.dp))
                Text(
                    stringResource(R.string.dashboard_login_prompt),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Spacer(modifier = Modifier.height(16.dp))
                Button(onClick = onNavigateToLogin) {
                    Text(stringResource(R.string.action_login))
                }
            }
        }
        return
    }

    PullToRefreshBox(
        isRefreshing = isRefreshing,
        onRefresh = { viewModel.refresh() },
        modifier = Modifier.fillMaxSize(),
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .background(Color(0xFF070B14))
                .padding(horizontal = 4.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            // Error card
            if (error != null) {
                Card(
                    colors = CardDefaults.cardColors(
                        containerColor = MaterialTheme.colorScheme.errorContainer,
                    ),
                ) {
                    Text(
                        error!!,
                        modifier = Modifier.padding(16.dp),
                        color = MaterialTheme.colorScheme.onErrorContainer,
                    )
                }
            }

            if (isAirplaneMode) {
                Text(stringResource(R.string.dashboard_airplane_mode), color = Color(0xFFF5B942))
            }
            if (isMobileDataOff && !isAirplaneMode) {
                Text(stringResource(R.string.dashboard_mobile_data_off), color = Color(0xFFF5B942))
            }
            if (simPukRequired) {
                Text(stringResource(R.string.dashboard_sim_puk_required), color = Color(0xFFFF4D6D))
            } else if (simPinRequired) {
                Text(stringResource(R.string.dashboard_sim_pin_required), color = Color(0xFFF5B942))
            }
            if (wanIPv4.isNotBlank()) {
                Text(com.openu60.core.format.DisplayFormat.ltr(wanIPv4), color = Color(0xFF8B9BB4))
            }

            DashboardHome(
                battery = battery,
                thermal = thermal,
                speed = speed,
                traffic = trafficStats,
                nr = nrSignal,
                lte = lteSignal,
                wifi = wifiStatus,
                deviceCount = connectedDevices.size,
                system = systemInfo,
                operator = operatorInfo,
                splitOn = splitEnabled,
                vpnName = vpnSsid,
                directName = directSsid,
                tunnels = vpnChoices,
                mobileDataOff = isMobileDataOff,
                onOpenDualWifi = onOpenDualWifi,
                onOpenSignal = onNavigateToSignal,
                onSelectTunnel = { id -> viewModel.selectVpn(id) },
                onReboot = { viewModel.reboot() },
                speedHistory = viewModel.speedHistory.collectAsState().value,
                usageUsed = viewModel.usageUsed.collectAsState().value,
                usageCap = viewModel.usageCap.collectAsState().value,
                statusLine = statusLine,
                updatedLabel = updatedLabel,
                modifier = Modifier.weight(1f),
            )
        }
    }
}
