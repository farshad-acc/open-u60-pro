package com.openu60.feature.dashboard

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.DataUsage
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Shield
import androidx.compose.material.icons.filled.VpnLock
import androidx.compose.material.icons.filled.Wifi
import androidx.compose.material.icons.filled.WifiTethering
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.openu60.R
import com.openu60.core.format.DisplayFormat
import com.openu60.core.model.BatteryStatus
import com.openu60.core.model.LTESignal
import com.openu60.core.model.NRSignal
import com.openu60.core.model.OperatorInfo
import com.openu60.core.model.SystemInfo
import com.openu60.core.model.ThermalStatus
import com.openu60.core.model.TrafficSpeed
import com.openu60.core.model.TrafficStats
import com.openu60.core.model.WifiStatus

@Composable
fun DashboardHome(
    battery: BatteryStatus,
    thermal: ThermalStatus,
    speed: TrafficSpeed,
    traffic: TrafficStats,
    nr: NRSignal,
    lte: LTESignal,
    wifi: WifiStatus,
    deviceCount: Int,
    system: SystemInfo,
    operator: OperatorInfo,
    splitOn: Boolean,
    vpnName: String,
    directName: String,
    tunnels: List<Map<String, Any?>>,
    mobileDataOff: Boolean,
    onOpenDualWifi: () -> Unit,
    onOpenSignal: () -> Unit = {},
    onSelectTunnel: (String) -> Unit,
    onReboot: () -> Unit,
    speedHistory: List<Float> = emptyList(),
    usageUsed: Long = traffic.rxBytes + traffic.txBytes,
    usageCap: Long = 0L,
    unreadSms: Int = 0,
    pickerInitiallyOpen: Boolean = false,
    statusLine: String = "",
    updatedLabel: String = "",
    modifier: Modifier = Modifier,
) {
    var showVpn by remember { mutableStateOf(pickerInitiallyOpen) }
    var showReboot by remember { mutableStateOf(false) }
    val active = tunnels.firstOrNull { it["enabled"] == true || it["active"] == true }
    val activeName = active?.get("name") as? String
    val wireguardOn = tunnels.any { it["id"] == "wireguard" && (it["enabled"] == true || it["active"] == true) }
    val vpnOn = active != null

    Box(modifier.fillMaxSize()) {
        Column(
            Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            DashboardTop(
                battery = battery,
                thermal = thermal,
                speed = speed,
                speedHistory = speedHistory,
                nr = nr,
                lte = lte,
                wifi = wifi,
                splitOn = splitOn,
                wireguardOn = wireguardOn,
                vpnOn = vpnOn,
                activeName = activeName,
                mobileDataOff = mobileDataOff,
                onOpenVpn = { showVpn = true },
                onToggleWireGuard = { onSelectTunnel(if (wireguardOn) "off" else "wireguard") },
                onOpenDualWifi = onOpenDualWifi,
                onOpenSignal = onOpenSignal,
                onReboot = { showReboot = true },
                statusLine = statusLine,
                updatedLabel = updatedLabel,
            )
            DashboardRest(
                operator = operator,
                vpnName = vpnName,
                directName = directName,
                deviceCount = deviceCount,
                system = system,
                battery = battery,
                usageUsed = usageUsed,
                usageCap = usageCap,
                unreadSms = unreadSms,
            )
        }
        if (showVpn) {
            Box(
                Modifier
                    .matchParentSize()
                    .background(Color(0x9E040810))
                    .clickable { showVpn = false },
            )
            VpnPickerSheet(
                tunnels = tunnels,
                onSelect = onSelectTunnel,
                onClose = { showVpn = false },
                modifier = Modifier.align(Alignment.BottomCenter),
            )
        }
    }

    if (showReboot) {
        AlertDialog(
            onDismissRequest = { showReboot = false },
            title = { Text(stringResource(R.string.dashboard_restart)) },
            text = { Text(stringResource(R.string.t_are_you_sure_you_want_to_084a936f)) },
            confirmButton = {
                TextButton(onClick = {
                    showReboot = false
                    onReboot()
                }) { Text(stringResource(R.string.dashboard_restart)) }
            },
            dismissButton = {
                TextButton(onClick = { showReboot = false }) { Text(stringResource(R.string.t_cancel_77dfd213)) }
            },
        )
    }
}

@Composable
fun DashboardTop(
    battery: BatteryStatus,
    thermal: ThermalStatus,
    speed: TrafficSpeed,
    speedHistory: List<Float>,
    nr: NRSignal,
    lte: LTESignal,
    wifi: WifiStatus,
    splitOn: Boolean,
    wireguardOn: Boolean,
    vpnOn: Boolean,
    activeName: String?,
    mobileDataOff: Boolean,
    onOpenVpn: () -> Unit,
    onToggleWireGuard: () -> Unit,
    onOpenDualWifi: () -> Unit,
    onOpenSignal: () -> Unit,
    onReboot: () -> Unit,
    statusLine: String = "",
    updatedLabel: String = "",
) {
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
            Column(
                Modifier
                    .weight(1f)
                    .background(CardBg, RoundedCornerShape(20.dp))
                    .border(1.dp, Cyan.copy(alpha = 0.22f), RoundedCornerShape(20.dp))
                    .padding(14.dp),
            ) {
                Text(stringResource(R.string.dashboard_connected), color = Green, fontWeight = FontWeight.Bold, fontSize = 15.sp)
                if (statusLine.isNotBlank()) {
                    Text(statusLine, color = TextC, fontSize = 12.sp, modifier = Modifier.padding(top = 4.dp))
                }
                if (updatedLabel.isNotBlank()) {
                    Text(updatedLabel, color = Muted, fontSize = 10.sp)
                }
                Text(
                    if (activeName != null) DisplayFormat.ltr(activeName) else stringResource(R.string.dashboard_no_vpn),
                    color = TextC,
                    fontSize = 12.sp,
                    modifier = Modifier.padding(top = 4.dp),
                )
            }
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                MiniStat(stringResource(R.string.dashboard_battery_short), DisplayFormat.percent(battery.capacity), Green)
                MiniStat(stringResource(R.string.dashboard_temp), DisplayFormat.ltr("${thermal.cpuTemp.toInt()}°"), Amber)
            }
        }

        val vpnStatus = if (vpnOn) activeName?.let { DisplayFormat.ltr(it) } ?: stringResource(R.string.dashboard_on) else stringResource(R.string.dashboard_off)
        val tiles = listOf(
            Tile("wg", stringResource(R.string.dashboard_wireguard), if (wireguardOn) stringResource(R.string.dashboard_on) else stringResource(R.string.dashboard_off), wireguardOn, false, Icons.Default.Shield, onToggleWireGuard),
            Tile("vpn", stringResource(R.string.vpn_tile), vpnStatus, vpnOn, false, Icons.Default.VpnLock, onOpenVpn),
            Tile("data", stringResource(R.string.dashboard_data_tile), if (mobileDataOff) stringResource(R.string.dashboard_off) else stringResource(R.string.dashboard_on), !mobileDataOff, false, Icons.Default.DataUsage, {}),
            Tile("wifi", stringResource(R.string.dashboard_wifi_tile), if (wifi.wifiOn) stringResource(R.string.dashboard_on) else stringResource(R.string.dashboard_off), wifi.wifiOn, false, Icons.Default.Wifi, {}),
            Tile("split", stringResource(R.string.two_wifi), if (splitOn) stringResource(R.string.dashboard_active) else stringResource(R.string.dashboard_off), splitOn, false, Icons.Default.WifiTethering, onOpenDualWifi),
            Tile("reboot", stringResource(R.string.dashboard_restart), stringResource(R.string.dashboard_hold), false, true, Icons.Default.Refresh, onReboot),
        )
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            tiles.chunked(3).forEach { row ->
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
                    row.forEach { DashTile(it, Modifier.weight(1f)) }
                }
            }
        }

        Section(stringResource(R.string.dashboard_speed), trailing = stringResource(R.string.dashboard_speed_window)) {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                Column {
                    Text(stringResource(R.string.dashboard_down), color = Muted, fontSize = 11.sp)
                    Text(DisplayFormat.speed(speed.downloadBytesPerSec), color = Cyan2, fontSize = 26.sp, fontWeight = FontWeight.Bold)
                }
                Column(horizontalAlignment = Alignment.End) {
                    Text(stringResource(R.string.dashboard_up), color = Muted, fontSize = 11.sp)
                    Text(DisplayFormat.speed(speed.uploadBytesPerSec), color = Blue, fontSize = 26.sp, fontWeight = FontWeight.Bold)
                }
            }
            SpeedSparkline(speedHistory)
        }

        Section(stringResource(R.string.dashboard_signal), onClick = onOpenSignal) {
            val rsrp = nr.rsrp ?: lte.rsrp
            val sinr = nr.sinr ?: lte.sinr
            Row(Modifier.fillMaxWidth()) {
                ArcGauge(
                    fraction = rsrp?.let { ((it + 140.0) / 70.0).toFloat() } ?: 0f,
                    value = if (rsrp != null) DisplayFormat.dbm(rsrp.toInt()) else DisplayFormat.ltr("--"),
                    caption = "RSRP",
                    color = Cyan,
                    modifier = Modifier.weight(1f),
                )
                ArcGauge(
                    fraction = sinr?.let { (it / 30.0).toFloat() } ?: 0f,
                    value = if (sinr != null) DisplayFormat.ltr("${sinr.toInt()} dB") else DisplayFormat.ltr("--"),
                    caption = "SINR",
                    color = Blue,
                    modifier = Modifier.weight(1f),
                )
            }
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp), modifier = Modifier.padding(top = 8.dp)) {
                bandChips(nr, lte).forEach { (label, on) -> Chip(label, on) }
            }
        }
    }
}

@Composable
fun DashboardRest(
    operator: OperatorInfo,
    vpnName: String,
    directName: String,
    deviceCount: Int,
    system: SystemInfo,
    battery: BatteryStatus,
    usageUsed: Long,
    usageCap: Long,
    unreadSms: Int,
) {
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Section(stringResource(R.string.dashboard_network_mode)) {
            Text(DisplayFormat.ltr(operator.provider.ifBlank { "--" }), color = TextC, fontWeight = FontWeight.SemiBold)
            Text(stringResource(R.string.dashboard_auto), color = Cyan2, fontSize = 12.sp)
            if (vpnName.isNotBlank()) Text(DisplayFormat.ltr(vpnName), color = Cyan2, fontSize = 12.sp)
            if (directName.isNotBlank()) Text(DisplayFormat.ltr(directName), color = Muted, fontSize = 12.sp)
        }
        Section(stringResource(R.string.dashboard_cpu)) {
            Row(Modifier.fillMaxWidth()) {
                ArcGauge(
                    fraction = (system.cpuUsagePercent / 100.0).toFloat(),
                    value = DisplayFormat.percent(system.cpuUsagePercent.toInt()),
                    caption = stringResource(R.string.dashboard_cpu),
                    color = Amber,
                    modifier = Modifier.weight(1f),
                )
                ArcGauge(
                    fraction = battery.capacity / 100f,
                    value = DisplayFormat.percent(battery.capacity),
                    caption = stringResource(R.string.dashboard_battery_short),
                    color = Green,
                    modifier = Modifier.weight(1f),
                )
            }
        }
        Section(stringResource(R.string.dashboard_usage_monthly)) {
            val fraction = if (usageCap > 0L) usageUsed.toFloat() / usageCap.toFloat() else 0f
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                UsageRing(
                    fraction = fraction,
                    center = DisplayFormat.bytes(usageUsed),
                    caption = if (usageCap > 0L) DisplayFormat.bytes(usageCap) else stringResource(R.string.dashboard_usage),
                )
                Column(Modifier.weight(1f)) {
                    Text(
                        if (usageCap > 0L) {
                            stringResource(R.string.dashboard_usage_of, DisplayFormat.bytes(usageUsed), DisplayFormat.bytes(usageCap))
                        } else {
                            DisplayFormat.bytes(usageUsed)
                        },
                        color = TextC,
                        fontWeight = FontWeight.Bold,
                        fontSize = 15.sp,
                    )
                    Text(stringResource(R.string.dashboard_usage_note), color = Muted, fontSize = 11.sp)
                }
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp), modifier = Modifier.fillMaxWidth()) {
            StripCell(deviceCount.toString(), stringResource(R.string.dashboard_devices_short), Modifier.weight(1f))
            StripCell(
                if (unreadSms > 0) unreadSms.toString() else "0",
                stringResource(R.string.dashboard_sms_unread),
                Modifier.weight(1f),
            )
            StripCell(formatUptime(system.uptime).ifBlank { "--" }, stringResource(R.string.dashboard_uptime), Modifier.weight(1f))
        }
    }
}

@Composable
fun VpnPickerSheet(
    tunnels: List<Map<String, Any?>>,
    onSelect: (String) -> Unit,
    onClose: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier
            .fillMaxWidth()
            .background(Color(0xFF161E30), RoundedCornerShape(topStart = 28.dp, topEnd = 28.dp))
            .padding(horizontal = 16.dp, vertical = 12.dp),
        verticalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        Box(
            Modifier
                .align(Alignment.CenterHorizontally)
                .padding(bottom = 8.dp)
                .background(Color.White.copy(alpha = 0.22f), RoundedCornerShape(2.dp))
                .fillMaxWidth(0.12f)
                .padding(vertical = 2.dp),
        )
        Text(stringResource(R.string.vpn_tile), color = TextC, fontWeight = FontWeight.Bold, fontSize = 18.sp)
        Text(stringResource(R.string.dashboard_vpn_lead), color = Muted, fontSize = 12.sp, modifier = Modifier.padding(bottom = 8.dp))
        tunnels.forEach { choice ->
            val id = choice["id"] as? String ?: return@forEach
            val name = choice["name"] as? String ?: id
            val supported = choice["supported"] != false
            val on = choice["enabled"] == true || choice["active"] == true
            TextButton(onClick = { onSelect(id) }, enabled = supported, modifier = Modifier.fillMaxWidth()) {
                Text(
                    DisplayFormat.ltr(name) + if (on) " · ${stringResource(R.string.dashboard_on)}" else if (!supported) " · ${stringResource(R.string.t_not_supported_on_this_fi_88a14386)}" else "",
                    color = if (on) Cyan else TextC,
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        }
        TextButton(onClick = { onSelect("off") }, modifier = Modifier.fillMaxWidth()) {
            Text(stringResource(R.string.vpn_off), color = Red, modifier = Modifier.fillMaxWidth())
        }
        TextButton(onClick = onClose, modifier = Modifier.fillMaxWidth()) {
            Text(stringResource(R.string.t_ok_9ce3bd42), color = Cyan)
        }
    }
}

private fun bandChips(nr: NRSignal, lte: LTESignal): List<Pair<String, Boolean>> {
    val chips = mutableListOf<Pair<String, Boolean>>()
    if (nr.band.isNotBlank()) chips += DisplayFormat.bandChip(nr.band, nr = true) to true
    if (lte.band.isNotBlank()) chips += DisplayFormat.bandChip(lte.band, nr = false) to nr.band.isBlank()
    lte.sccCarriers.take(3).forEach { carrier ->
        if (carrier.band.isNotBlank()) chips += DisplayFormat.bandChip(carrier.band, nr = false) to false
    }
    return chips
}

private data class Tile(
    val id: String,
    val name: String,
    val status: String,
    val on: Boolean,
    val hold: Boolean,
    val icon: ImageVector,
    val click: () -> Unit,
)

@Composable
private fun DashTile(tile: Tile, modifier: Modifier) {
    val border = when {
        tile.hold -> Amber.copy(alpha = 0.4f)
        tile.on -> Cyan.copy(alpha = 0.45f)
        else -> Red.copy(alpha = 0.25f)
    }
    val tint = when {
        tile.hold -> Amber
        tile.on -> Cyan
        else -> Muted2
    }
    Column(
        modifier
            .border(1.dp, border, RoundedCornerShape(18.dp))
            .background(CardBg, RoundedCornerShape(18.dp))
            .clickable(onClick = tile.click)
            .padding(vertical = 8.dp, horizontal = 6.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        androidx.compose.material3.Icon(tile.icon, contentDescription = null, tint = tint)
        Text(tile.name, color = if (tile.on) Cyan2 else TextC, fontWeight = FontWeight.SemiBold, fontSize = 12.sp, textAlign = TextAlign.Center)
        Text(tile.status, color = tint, fontSize = 10.sp, textAlign = TextAlign.Center, maxLines = 1)
    }
}

@Composable
private fun MiniStat(label: String, value: String, color: Color) {
    Column(
        Modifier
            .background(CardBg, RoundedCornerShape(14.dp))
            .padding(horizontal = 10.dp, vertical = 6.dp),
    ) {
        Text(label, color = Muted, fontSize = 10.sp)
        Text(value, color = color, fontWeight = FontWeight.Bold, fontSize = 13.sp)
    }
}

@Composable
private fun Section(
    title: String,
    trailing: String? = null,
    onClick: (() -> Unit)? = null,
    content: @Composable () -> Unit,
) {
    Column(
        Modifier
            .fillMaxWidth()
            .background(CardBg, RoundedCornerShape(20.dp))
            .then(if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier)
            .padding(12.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text(title, color = Muted, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
            if (trailing != null) Text(trailing, color = Muted2, fontSize = 10.sp)
        }
        content()
    }
}

@Composable
private fun Chip(text: String, on: Boolean) {
    Text(
        text,
        color = if (on) Cyan2 else Muted,
        fontSize = 11.sp,
        fontWeight = FontWeight.SemiBold,
        modifier = Modifier
            .background(if (on) Cyan.copy(alpha = 0.16f) else Color(0xFF1A2436), RoundedCornerShape(99.dp))
            .padding(horizontal = 9.dp, vertical = 4.dp),
    )
}

private fun formatUptime(seconds: Int): String {
    if (seconds <= 0) return ""
    val days = seconds / 86400
    val hours = (seconds % 86400) / 3600
    return if (days > 0) "${days}d ${hours}h" else "${hours}h"
}

@Composable
private fun StripCell(value: String, label: String, modifier: Modifier) {
    Column(
        modifier
            .background(CardBg, RoundedCornerShape(16.dp))
            .padding(vertical = 10.dp, horizontal = 4.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(value, color = TextC, fontWeight = FontWeight.Bold, fontSize = 14.sp, textAlign = TextAlign.Center)
        Text(label, color = Muted, fontSize = 10.sp, textAlign = TextAlign.Center)
    }
}
