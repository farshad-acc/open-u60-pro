package com.openu60.feature.router

import com.openu60.R
import androidx.compose.ui.res.stringResource
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun RouterSettingsListScreen(
    onNavigateToMobileNetwork: () -> Unit,
    onNavigateToNetworkMode: () -> Unit,
    onNavigateToCellLock: () -> Unit,
    onNavigateToSTC: () -> Unit,
    onNavigateToSignalDetect: () -> Unit,
    onNavigateToSIM: () -> Unit,
    onNavigateToRouterESim: () -> Unit,
    onNavigateToSTK: () -> Unit,
    onNavigateToWiFi: () -> Unit,
    onNavigateToDualWifi: () -> Unit = {},
    onNavigateToLink: () -> Unit = {},
    onNavigateToGuestWiFi: () -> Unit,
    onNavigateToAPN: () -> Unit,
    onNavigateToLAN: () -> Unit,
    onNavigateToDNS: () -> Unit,
    onNavigateToFirewall: () -> Unit,
    onNavigateToTelemetryBlocker: () -> Unit,
    onNavigateToWireGuard: () -> Unit,
    onNavigateToXray: () -> Unit,
    onNavigateToVPNPassthrough: () -> Unit,
    onNavigateToQoS: () -> Unit,
    onNavigateToDeviceControl: () -> Unit,
    onNavigateToScheduleReboot: () -> Unit,
    onNavigateToVpnHub: () -> Unit,
    onNavigateToDataUsage: () -> Unit,
    onNavigateToTtl: () -> Unit,
    onNavigateToClients: () -> Unit,
    onNavigateToUsb: () -> Unit,
    onNavigateToScheduler: () -> Unit,
    onNavigateToDeviceInfo: () -> Unit,
    onNavigateToSms: () -> Unit,
    onNavigateToStock: (String) -> Unit,
) {
    Scaffold(
        topBar = {
            TopAppBar(title = { Text(stringResource(R.string.home_topics)) })
        },
    ) { padding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(padding)
                .verticalScroll(rememberScrollState())
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            SectionHeader(stringResource(R.string.topic_vpn))
            SettingsItem(Icons.Default.VpnLock, stringResource(R.string.topic_vpn), onClick = onNavigateToVpnHub)
            SettingsItem(Icons.Default.VpnLock, stringResource(R.string.t_wireguard_5edc9fed), onClick = onNavigateToWireGuard)
            SettingsItem(Icons.Default.Security, stringResource(R.string.t_v2ray_xray_6b81ee5e), onClick = onNavigateToXray)
            SettingsItem(Icons.Default.VpnKey, stringResource(R.string.t_alg_sip_passthrough_3fcb479a), onClick = onNavigateToVPNPassthrough)
            SettingsItem(Icons.Default.Hub, stringResource(R.string.link_title), onClick = onNavigateToLink)

            SectionHeader(stringResource(R.string.topic_wifi))
            SettingsItem(Icons.Default.Wifi, stringResource(R.string.t_wifi_settings_29bfa125), onClick = onNavigateToWiFi)
            SettingsItem(Icons.Default.Wifi, stringResource(R.string.two_wifi), onClick = onNavigateToDualWifi)
            SettingsItem(Icons.Default.WifiTethering, stringResource(R.string.t_guest_wifi_c22ff693), onClick = onNavigateToGuestWiFi)
            SettingsItem(Icons.Default.Wifi, "WPS, channel, NFC, MAC filter, mesh", onClick = { onNavigateToStock("wifi") })

            SectionHeader(stringResource(R.string.topic_mobile))
            SettingsItem(Icons.Default.CellTower, stringResource(R.string.t_mobile_network_f928488d), onClick = onNavigateToMobileNetwork)
            SettingsItem(Icons.Default.SettingsInputAntenna, "Network Mode", onClick = onNavigateToNetworkMode)
            SettingsItem(Icons.Default.Lock, "Cell Lock", onClick = onNavigateToCellLock)
            SettingsItem(Icons.Default.Hub, "STC", onClick = onNavigateToSTC)
            SettingsItem(Icons.Default.Radar, "Signal Detection", onClick = onNavigateToSignalDetect)
            SettingsItem(Icons.Default.SimCard, "SIM Card", onClick = onNavigateToSIM)
            SettingsItem(Icons.Default.SimCardDownload, "eSIM Profiles", onClick = onNavigateToRouterESim)
            SettingsItem(Icons.Default.Dialpad, "SIM Services (STK)", onClick = onNavigateToSTK)
            SettingsItem(Icons.Default.Language, "APN", onClick = onNavigateToAPN)

            SectionHeader(stringResource(R.string.topic_internet))
            SettingsItem(Icons.Default.Dns, "DNS", onClick = onNavigateToDNS)
            SettingsItem(Icons.Default.Router, "LAN / DHCP", onClick = onNavigateToLAN)
            SettingsItem(Icons.Default.SwapHoriz, stringResource(R.string.ttl_title), onClick = onNavigateToTtl)
            SettingsItem(Icons.Default.DataUsage, stringResource(R.string.topic_data), onClick = onNavigateToDataUsage)
            SettingsItem(Icons.Default.Language, "DDNS, bind, ping, port mapping", onClick = { onNavigateToStock("internet") })

            SectionHeader(stringResource(R.string.topic_security))
            SettingsItem(Icons.Default.Shield, "Firewall", onClick = onNavigateToFirewall)
            SettingsItem(Icons.Default.VisibilityOff, "Telemetry Blocker", onClick = onNavigateToTelemetryBlocker)

            SectionHeader(stringResource(R.string.topic_devices))
            SettingsItem(Icons.Default.Devices, "Clients", onClick = onNavigateToClients)
            SettingsItem(Icons.Default.Speed, "QoS", onClick = onNavigateToQoS)
            SettingsItem(Icons.Default.FamilyRestroom, "Child guardian", onClick = { onNavigateToStock("devices") })

            SectionHeader(stringResource(R.string.topic_messages))
            SettingsItem(Icons.Default.Sms, stringResource(R.string.topic_messages), onClick = onNavigateToSms)

            SectionHeader(stringResource(R.string.topic_system))
            SettingsItem(Icons.Default.SettingsPower, "Device Controls", onClick = onNavigateToDeviceControl)
            SettingsItem(Icons.Default.Schedule, "Scheduled Reboot", onClick = onNavigateToScheduleReboot)
            SettingsItem(Icons.Default.Schedule, "Scheduler", onClick = onNavigateToScheduler)
            SettingsItem(Icons.Default.Usb, "USB", onClick = onNavigateToUsb)
            SettingsItem(Icons.Default.Info, "Device info", onClick = onNavigateToDeviceInfo)
            SettingsItem(Icons.Default.SystemUpdate, "Firmware, time, backup, VoIP", onClick = { onNavigateToStock("system") })
        }
    }
}

@Composable
private fun SectionHeader(title: String) {
    Text(
        title,
        style = MaterialTheme.typography.titleSmall,
        color = MaterialTheme.colorScheme.primary,
        modifier = Modifier.padding(bottom = 4.dp),
    )
}

@Composable
private fun SettingsItem(
    icon: ImageVector,
    title: String,
    onClick: () -> Unit,
) {
    Card(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick),
    ) {
        Row(
            modifier = Modifier.padding(16.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(
                icon,
                contentDescription = null,
                modifier = Modifier.size(24.dp),
                tint = MaterialTheme.colorScheme.primary,
            )
            Spacer(modifier = Modifier.width(16.dp))
            Text(
                title,
                style = MaterialTheme.typography.bodyLarge,
                fontWeight = FontWeight.Medium,
                modifier = Modifier.weight(1f),
            )
            Icon(
                Icons.Default.ChevronRight,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}
