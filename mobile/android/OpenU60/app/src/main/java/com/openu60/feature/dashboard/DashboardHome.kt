package com.openu60.feature.dashboard

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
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
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.openu60.R
import com.openu60.core.format.DisplayFormat
import com.openu60.core.model.BatteryStatus
import com.openu60.core.model.LTECarrier
import com.openu60.core.model.LTESignal
import com.openu60.core.model.NRSignal
import com.openu60.core.model.OperatorInfo
import com.openu60.core.model.SystemInfo
import com.openu60.core.model.ThermalStatus
import com.openu60.core.model.TrafficSpeed
import com.openu60.core.model.TrafficStats
import com.openu60.core.model.WifiStatus

private val CardBg = Color(0xE6141C2C)
private val Line = Color(0x1ABAD0F0)
private val Cyan = Color(0xFF2EE6C8)
private val Cyan2 = Color(0xFF7CF4E0)
private val Green = Color(0xFF3DDC97)
private val Amber = Color(0xFFF5B942)
private val Blue = Color(0xFF6EA0FF)
private val Red = Color(0xFFFF4D6D)
private val TextC = Color(0xFFF3F6FB)
private val Muted = Color(0xFF8B9BB4)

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
) {
    var showVpn by remember { mutableStateOf(false) }
    var showReboot by remember { mutableStateOf(false) }
    val active = tunnels.firstOrNull { it["enabled"] == true || it["active"] == true }
    val activeName = active?.get("name") as? String
    val wireguardOn = tunnels.any { it["id"] == "wireguard" && (it["enabled"] == true || it["active"] == true) }
    val xrayOn = tunnels.any { it["id"] == "xray" && (it["enabled"] == true || it["active"] == true) }

    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
            Column(
                Modifier
                    .weight(1f)
                    .background(CardBg, RoundedCornerShape(20.dp))
                    .padding(14.dp),
            ) {
                Text(stringResource(R.string.dashboard_connected), color = Green, fontWeight = FontWeight.Bold, fontSize = 15.sp)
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

        val tiles = listOf(
            Tile("wireguard", stringResource(R.string.t_wireguard_5edc9fed), wireguardOn, false) { showVpn = true },
            Tile("xray", "V2Ray", xrayOn, false) { showVpn = true },
            Tile("data", stringResource(R.string.dashboard_data_tile), !mobileDataOff, false) {},
            Tile("wifi", stringResource(R.string.dashboard_wifi_tile), wifi.wifiOn, false) {},
            Tile("split", stringResource(R.string.two_wifi), splitOn, false, onOpenDualWifi),
            Tile("reboot", stringResource(R.string.dashboard_restart), false, true) { showReboot = true },
        )
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            tiles.chunked(3).forEach { row ->
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
                    row.forEach { tile ->
                        DashTile(tile, Modifier.weight(1f))
                    }
                }
            }
        }

        Section(stringResource(R.string.dashboard_speed)) {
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
            Text(DisplayFormat.bytes(traffic.rxBytes + traffic.txBytes), color = Muted, fontSize = 11.sp)
        }

        Section(stringResource(R.string.dashboard_signal), onClick = onOpenSignal) {
            val rsrp = nr.rsrp ?: lte.rsrp
            val sinr = nr.sinr ?: lte.sinr
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceEvenly) {
                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    Text(if (rsrp != null) DisplayFormat.dbm(rsrp.toInt()) else DisplayFormat.ltr("--"), color = TextC, fontWeight = FontWeight.Bold, fontSize = 16.sp)
                    Text("RSRP", color = Muted, fontSize = 10.sp)
                }
                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    Text(if (sinr != null) DisplayFormat.ltr("${sinr.toInt()} dB") else DisplayFormat.ltr("--"), color = TextC, fontWeight = FontWeight.Bold, fontSize = 16.sp)
                    Text("SINR", color = Muted, fontSize = 10.sp)
                }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp), modifier = Modifier.padding(top = 8.dp)) {
                if (nr.band.isNotBlank()) Chip(DisplayFormat.bandChip(nr.band, nr = true), on = true)
                if (lte.band.isNotBlank()) Chip(DisplayFormat.bandChip(lte.band, nr = false), on = nr.band.isBlank())
                lte.sccCarriers.take(2).forEach { Chip(DisplayFormat.bandChip(it.band, nr = false), on = false) }
            }
        }

        Section(stringResource(R.string.dashboard_network_mode)) {
            Text(DisplayFormat.ltr(operator.provider.ifBlank { "--" }), color = TextC, fontWeight = FontWeight.SemiBold)
            Text(
                stringResource(R.string.dashboard_apn_dns),
                color = Muted,
                fontSize = 11.sp,
            )
            if (vpnName.isNotBlank() || directName.isNotBlank()) {
                Text(DisplayFormat.ltr(vpnName), color = Cyan2, fontSize = 12.sp)
                Text(DisplayFormat.ltr(directName), color = Muted, fontSize = 12.sp)
            }
        }

        Row(horizontalArrangement = Arrangement.spacedBy(6.dp), modifier = Modifier.fillMaxWidth()) {
            StripCell(deviceCount.toString(), stringResource(R.string.dashboard_devices_short), Modifier.weight(1f))
            StripCell(DisplayFormat.bytes(traffic.rxBytes + traffic.txBytes), stringResource(R.string.dashboard_usage), Modifier.weight(1f))
            StripCell(formatUptime(system.uptime).ifBlank { "--" }, stringResource(R.string.dashboard_uptime), Modifier.weight(1f))
        }
    }

    if (showVpn) {
        AlertDialog(
            onDismissRequest = { showVpn = false },
            containerColor = Color(0xFF161E30),
            titleContentColor = TextC,
            textContentColor = TextC,
            title = { Text(stringResource(R.string.vpn_tile)) },
            text = {
                Column {
                    tunnels.forEach { choice ->
                        val id = choice["id"] as? String ?: return@forEach
                        val name = choice["name"] as? String ?: id
                        val supported = choice["supported"] != false
                        val on = choice["enabled"] == true || choice["active"] == true
                        TextButton(onClick = { onSelectTunnel(id) }, enabled = supported) {
                            Text(
                                DisplayFormat.ltr(name) + if (on) " · ${stringResource(R.string.dashboard_on)}" else if (!supported) " · ${stringResource(R.string.t_not_supported_on_this_fi_88a14386)}" else "",
                                color = if (on) Cyan else TextC,
                            )
                        }
                    }
                    TextButton(onClick = { onSelectTunnel("off") }) { Text(stringResource(R.string.vpn_off), color = Red) }
                }
            },
            confirmButton = { TextButton(onClick = { showVpn = false }) { Text(stringResource(R.string.t_ok_9ce3bd42), color = Cyan) } },
        )
    }
    if (showReboot) {
        AlertDialog(
            onDismissRequest = { showReboot = false },
            title = { Text(stringResource(R.string.dashboard_restart)) },
            text = { Text(stringResource(R.string.t_are_you_sure_you_want_to_084a936f)) },
            confirmButton = {
                TextButton(onClick = { showReboot = false; onReboot() }) { Text(stringResource(R.string.dashboard_restart)) }
            },
            dismissButton = { TextButton(onClick = { showReboot = false }) { Text(stringResource(R.string.t_cancel_77dfd213)) } },
        )
    }
}

private data class Tile(val id: String, val name: String, val on: Boolean, val hold: Boolean, val click: () -> Unit)

@Composable
private fun DashTile(tile: Tile, modifier: Modifier) {
    val border = when {
        tile.hold -> Amber.copy(alpha = 0.4f)
        tile.on -> Cyan.copy(alpha = 0.45f)
        else -> Red.copy(alpha = 0.25f)
    }
    Column(
        modifier
            .border(1.dp, border, RoundedCornerShape(18.dp))
            .background(CardBg, RoundedCornerShape(18.dp))
            .clickable(onClick = tile.click)
            .padding(vertical = 14.dp, horizontal = 6.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(tile.name, color = if (tile.on) Cyan2 else TextC, fontWeight = FontWeight.SemiBold, fontSize = 12.sp, textAlign = TextAlign.Center)
        Text(
            when {
                tile.hold -> stringResource(R.string.dashboard_hold)
                tile.on -> stringResource(R.string.dashboard_on)
                else -> stringResource(R.string.dashboard_off)
            },
            color = when {
                tile.hold -> Amber
                tile.on -> Cyan
                else -> Red
            },
            fontSize = 10.sp,
        )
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
private fun Section(title: String, onClick: (() -> Unit)? = null, content: @Composable () -> Unit) {
    Column(
        Modifier
            .fillMaxWidth()
            .background(CardBg, RoundedCornerShape(20.dp))
            .then(if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier)
            .padding(12.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Text(title, color = Muted, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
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

@Preview(showBackground = true, locale = "fa", widthDp = 390, heightDp = 844)
@Composable
private fun DashboardHomePreview() {
    Column(Modifier.background(Color(0xFF070B14)).padding(14.dp)) {
        DashboardHome(
            battery = BatteryStatus(capacity = 78),
            thermal = ThermalStatus(cpuTemp = 41.0),
            speed = TrafficSpeed(downloadBytesPerSec = 6_075_000.0, uploadBytesPerSec = 1_537_500.0),
            traffic = TrafficStats(rxBytes = 12_400_000_000, txBytes = 800_000_000),
            nr = NRSignal(rsrp = -89.0, sinr = 18.0, band = "n78"),
            lte = LTESignal(rsrp = -101.0, sinr = 12.0, band = "LTE BAND 3", sccCarriers = listOf(LTECarrier(band = "B7", rsrp = -101.0))),
            wifi = WifiStatus(wifiOn = true, ssid2g = "_-Farshad-_"),
            deviceCount = 8,
            system = SystemInfo(uptime = 2 * 86400 + 5 * 3600),
            operator = OperatorInfo(provider = "Irancell", networkType = "NSA"),
            splitOn = true,
            vpnName = "_-Farshad-_",
            directName = "-Farshad-",
            tunnels = listOf(
                mapOf("id" to "wireguard", "name" to "WireGuard", "enabled" to true, "supported" to true),
                mapOf("id" to "xray", "name" to "V2Ray", "enabled" to false, "supported" to true),
            ),
            mobileDataOff = false,
            onOpenDualWifi = {},
            onSelectTunnel = {},
            onReboot = {},
        )
    }
}
