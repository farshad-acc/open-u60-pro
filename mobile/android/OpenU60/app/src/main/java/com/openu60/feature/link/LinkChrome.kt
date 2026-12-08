package com.openu60.feature.link

import android.graphics.Bitmap
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.google.zxing.BarcodeFormat
import com.openu60.R
import com.google.zxing.qrcode.QRCodeWriter
import com.openu60.core.format.DisplayFormat

val LinkBg = Color(0xFF070B14)
val LinkCard = Color(0xE6141C2C)
val LinkCyan = Color(0xFF2EE6C8)
val LinkText = Color(0xFFF3F6FB)
val LinkMuted = Color(0xFF8B9BB4)
private val LinkInk = Color(0xFF04221C)

data class DeviceRule(val name: String, val mac: String, val mode: String)

@Composable
fun LinkCard(title: String, modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    Column(
        modifier
            .fillMaxWidth()
            .background(LinkCard, RoundedCornerShape(20.dp))
            .padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text(title, color = LinkMuted, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
        content()
    }
}

@Composable
fun LinkText(text: String, muted: Boolean = false) {
    Text(text, color = if (muted) LinkMuted else LinkText, fontSize = if (muted) 12.sp else 14.sp)
}

@Composable
fun LinkButton(text: String, onClick: () -> Unit, modifier: Modifier = Modifier) {
    Box(
        modifier
            .fillMaxWidth()
            .background(LinkCyan, RoundedCornerShape(16.dp))
            .clickable(onClick = onClick)
            .padding(vertical = 12.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(text, color = LinkInk, fontWeight = FontWeight.Bold)
    }
}

@Composable
fun WifiQr(payload: String, modifier: Modifier = Modifier) {
    val bitmap = rememberQr(payload)
    if (bitmap != null) {
        Image(bitmap.asImageBitmap(), contentDescription = null, modifier = modifier.size(180.dp).background(Color.White, RoundedCornerShape(12.dp)).padding(8.dp))
    }
}

@Composable
private fun rememberQr(payload: String): Bitmap? {
    return androidx.compose.runtime.remember(payload) {
        runCatching {
            val matrix = QRCodeWriter().encode(payload, BarcodeFormat.QR_CODE, 512, 512)
            val bitmap = Bitmap.createBitmap(matrix.width, matrix.height, Bitmap.Config.ARGB_8888)
            for (x in 0 until matrix.width) {
                for (y in 0 until matrix.height) {
                    bitmap.setPixel(x, y, if (matrix.get(x, y)) 0xFF04221C.toInt() else 0xFFFFFFFF.toInt())
                }
            }
            bitmap
        }.getOrNull()
    }
}

@Composable
fun GuestShareCard(ssid: String, password: String, onShare: (String) -> Unit = {}) {
    var choice by remember { mutableStateOf("1h") }
    val remaining = when (choice) {
        "1d" -> androidx.compose.ui.res.stringResource(com.openu60.R.string.guest_left_d)
        "1w" -> androidx.compose.ui.res.stringResource(com.openu60.R.string.guest_left_w)
        else -> androidx.compose.ui.res.stringResource(com.openu60.R.string.guest_left_h)
    }
    LinkCard(androidx.compose.ui.res.stringResource(com.openu60.R.string.guest_share)) {
        WifiQr(wifiPayload(ssid, password))
        LtrLine(ssid)
        LinkText(remaining, muted = true)
        ChoiceRow(
            listOf("1h", "1d", "1w"),
            choice,
            labels = mapOf(
                "1h" to stringResource(R.string.guest_chip_h),
                "1d" to stringResource(R.string.guest_chip_d),
                "1w" to stringResource(R.string.guest_chip_w),
            ),
        ) { choice = it }
        LinkButton(androidx.compose.ui.res.stringResource(com.openu60.R.string.guest_share_send), {
            onShare(wifiPayload(ssid, password))
        })
    }
}

fun wifiPayload(ssid: String, password: String): String {
    return "WIFI:T:WPA;S:${ssid.replace(";", "\\;")};P:${password.replace(";", "\\;")};;"
}

@Composable
fun SignalChartBody(rsrp: List<Float>, sinr: List<Float>, onCsv: () -> Unit = {}) {
    Column(Modifier.fillMaxWidth().background(LinkBg).padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        LinkCard("RSRP") {
            com.openu60.feature.dashboard.SpeedSparkline(rsrp)
            LtrLine(rsrp.lastOrNull()?.toInt()?.let { "$it dBm" } ?: "—")
        }
        LinkCard("SINR") {
            com.openu60.feature.dashboard.SpeedSparkline(sinr)
            LtrLine(sinr.lastOrNull()?.toInt()?.let { "$it dB" } ?: "—")
        }
        LinkButton(androidx.compose.ui.res.stringResource(com.openu60.R.string.signal_export), onCsv)
    }
}

@Composable
fun DeviceRulesBody(rules: List<DeviceRule>, onSelect: (String, String) -> Unit = { _, _ -> }) {
    Column(Modifier.fillMaxWidth().background(LinkBg).padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        rules.forEach { rule ->
            LinkCard(rule.name.ifBlank { rule.mac }) {
                LtrLine(rule.mac)
                ChoiceRow(listOf("direct", "tunnel", "blocked"), rule.mode, labels = modeLabels()) {
                    onSelect(rule.mac, it)
                }
            }
        }
    }
}

@Composable
fun StaBody(supported: Boolean, ssid: String) {
    Column(Modifier.fillMaxWidth().background(LinkBg).padding(16.dp)) {
        LinkCard(stringResource(R.string.sta_title)) {
            if (!supported) LinkText(staNote("Not supported on this firmware")) else LtrLine(ssid)
        }
    }
}

@Composable
fun SchedulerBody(rows: List<Pair<String, String>>) {
    Column(Modifier.fillMaxWidth().background(LinkBg).padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        rows.forEach { (title, whenText) ->
            val shown = localizeSchedule(whenText)
            LinkCard(localizeSchedule(title)) {
                if (shown.any { it.isDigit() }) LtrLine(shown) else LinkText(shown)
            }
        }
    }
}

@Composable
fun LtrLine(text: String) {
    Text(DisplayFormat.ltr(text), color = LinkText, fontWeight = FontWeight.SemiBold, textAlign = TextAlign.End, modifier = Modifier.fillMaxWidth())
}

@Composable
fun modeLabels(): Map<String, String> = mapOf(
    "blocked" to stringResource(R.string.mode_blocked),
    "tunnel" to stringResource(R.string.mode_tunnel),
    "direct" to stringResource(R.string.mode_direct),
)

@Composable
fun staNote(note: String): String {
    return if (note.contains("Not supported", ignoreCase = true)) {
        stringResource(R.string.sta_unsupported)
    } else {
        note
    }
}

@Composable
fun localizeSchedule(text: String): String {
    val words = listOf(
        "Wi-Fi" to stringResource(R.string.sched_wifi),
        "Tunnel" to stringResource(R.string.sched_tunnel),
        "Reboot" to stringResource(R.string.sched_reboot),
        "Sunday" to stringResource(R.string.day_sunday),
        "Monday" to stringResource(R.string.day_monday),
        "Tuesday" to stringResource(R.string.day_tuesday),
        "Wednesday" to stringResource(R.string.day_wednesday),
        "Thursday" to stringResource(R.string.day_thursday),
        "Friday" to stringResource(R.string.day_friday),
        "Saturday" to stringResource(R.string.day_saturday),
        "Sun" to stringResource(R.string.day_sun),
        "Mon" to stringResource(R.string.day_mon),
        "Tue" to stringResource(R.string.day_tue),
        "Wed" to stringResource(R.string.day_wed),
        "Thu" to stringResource(R.string.day_thu),
        "Fri" to stringResource(R.string.day_fri),
        "Sat" to stringResource(R.string.day_sat),
    )
    var out = text
    words.forEach { (english, persian) -> out = out.replace(english, persian) }
    return out
}

@Composable
fun ChoiceRow(
    options: List<String>,
    selected: String,
    labels: Map<String, String> = emptyMap(),
    onSelect: (String) -> Unit,
) {
    Row(horizontalArrangement = Arrangement.spacedBy(6.dp), modifier = Modifier.fillMaxWidth()) {
        options.forEach { option ->
            val on = option == selected
            Text(
                labels[option] ?: option,
                color = if (on) LinkInk else LinkText,
                fontSize = 12.sp,
                fontWeight = FontWeight.SemiBold,
                modifier = Modifier
                    .weight(1f)
                    .background(if (on) LinkCyan else Color(0xFF1A2436), RoundedCornerShape(12.dp))
                    .clickable { onSelect(option) }
                    .padding(vertical = 8.dp),
                textAlign = TextAlign.Center,
            )
        }
    }
}
