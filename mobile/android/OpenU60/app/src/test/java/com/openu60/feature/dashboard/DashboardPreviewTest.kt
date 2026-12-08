package com.openu60.feature.dashboard

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import com.openu60.core.model.BatteryStatus
import com.openu60.core.model.LTECarrier
import com.openu60.core.model.LTESignal
import com.openu60.core.model.NRSignal
import com.openu60.core.model.OperatorInfo
import com.openu60.core.model.SystemInfo
import com.openu60.core.model.ThermalStatus
import com.openu60.core.model.TrafficSpeed
import com.openu60.core.model.WifiStatus
import com.openu60.navigation.OpenBottomBar
import com.openu60.ui.theme.fontFamilyFor
import com.openu60.ui.theme.withFont
import com.github.takahirom.roborazzi.captureRoboImage
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [33], qualifiers = "fa-rIR-w360dp-h780dp-xxhdpi")
class DashboardPreviewTest {
    private val out = File("/opt/cursor/artifacts/previews")

    @Test
    fun dashboardTop() {
        captureRoboImage(File(out, "01-dashboard-top.png")) {
            PreviewFrame {
                Column(Modifier.width(360.dp).background(DashBg)) {
                    DashboardTop(
                        battery = sampleBattery,
                        thermal = sampleThermal,
                        speed = sampleSpeed,
                        speedHistory = sampleHistory,
                        nr = sampleNr,
                        lte = sampleLte,
                        wifi = sampleWifi,
                        splitOn = true,
                        wireguardOn = true,
                        vpnOn = true,
                        activeName = "WireGuard",
                        mobileDataOff = false,
                        onOpenVpn = {},
                        onToggleWireGuard = {},
                        onOpenDualWifi = {},
                        onOpenSignal = {},
                        onReboot = {},
                        statusLine = "همه‌چیز سالم است · تونل وصل · سیگنال خوب",
                        updatedLabel = "به‌روز شده ۳ ثانیه پیش",
                    )
                    OpenBottomBar(selectedRoute = "dashboard", onSelect = {})
                }
            }
        }
    }

    @Test
    fun dashboardScrolled() {
        captureRoboImage(File(out, "02-dashboard-scrolled.png")) {
            PreviewFrame {
                Column(Modifier.width(360.dp).background(DashBg).padding(14.dp)) {
                    DashboardRest(
                        operator = OperatorInfo(provider = "Irancell", networkType = "NSA"),
                        vpnName = "Farshad-_",
                        directName = "-Farshad-",
                        deviceCount = 7,
                        system = sampleSystem,
                        battery = sampleBattery,
                        usageUsed = (12.4 * 1024.0 * 1024 * 1024).toLong(),
                        usageCap = 40L * 1024 * 1024 * 1024,
                        unreadSms = 3,
                    )
                    OpenBottomBar(selectedRoute = "dashboard", onSelect = {})
                }
            }
        }
    }

    @Test
    fun dualWifi() {
        captureRoboImage(File(out, "03-dual-wifi.png")) {
            PreviewFrame {
                Column(Modifier.width(360.dp).background(DashBg).padding(14.dp)) {
                    DualWifiForm(
                        enabled = true,
                        onEnabled = {},
                        vpnName = "Farshad-_",
                        onVpnName = {},
                        directName = "-Farshad-",
                        onDirectName = {},
                        vpnKey = "••••••••",
                        onVpnKey = {},
                        directKey = "••••••••",
                        onDirectKey = {},
                        vpnBand = "both",
                        onVpnBand = {},
                        directBand = "5g",
                        onDirectBand = {},
                        message = null,
                        onSave = {},
                    )
                    OpenBottomBar(selectedRoute = "router", onSelect = {})
                }
            }
        }
    }

    @Test
    fun vpnPicker() {
        captureRoboImage(File(out, "04-vpn-picker.png")) {
            PreviewFrame {
                Box(Modifier.size(360.dp, 780.dp).background(DashBg)) {
                    DashboardHome(
                        battery = sampleBattery,
                        thermal = sampleThermal,
                        speed = sampleSpeed,
                        traffic = com.openu60.core.model.TrafficStats(rxBytes = 12_400_000_000L, txBytes = 800_000_000L),
                        nr = sampleNr,
                        lte = sampleLte,
                        wifi = sampleWifi,
                        deviceCount = 7,
                        system = sampleSystem,
                        operator = OperatorInfo(provider = "Irancell", networkType = "NSA"),
                        splitOn = true,
                        vpnName = "Farshad-_",
                        directName = "-Farshad-",
                        tunnels = sampleTunnels,
                        mobileDataOff = false,
                        onOpenDualWifi = {},
                        onSelectTunnel = {},
                        onReboot = {},
                        speedHistory = sampleHistory,
                        usageUsed = (12.4 * 1024.0 * 1024 * 1024).toLong(),
                        usageCap = 40L * 1024 * 1024 * 1024,
                        unreadSms = 3,
                        pickerInitiallyOpen = true,
                        modifier = Modifier.fillMaxSize().padding(bottom = 64.dp),
                    )
                    OpenBottomBar(
                        selectedRoute = "dashboard",
                        onSelect = {},
                        modifier = Modifier.align(Alignment.BottomCenter),
                    )
                }
            }
        }
    }
}

private val sampleBattery = BatteryStatus(capacity = 78)
private val sampleThermal = ThermalStatus(cpuTemp = 41.0)
private val sampleSpeed = TrafficSpeed(downloadBytesPerSec = 1_550_000.0, uploadBytesPerSec = 387_500.0)
private val sampleSystem = SystemInfo(cpuUsagePercent = 23.0, uptime = 2 * 86400 + 5 * 3600)
private val sampleWifi = WifiStatus(wifiOn = true)
private val sampleNr = NRSignal(rsrp = -95.0, sinr = 18.0, band = "n78")
private val sampleLte = LTESignal(
    rsrp = -101.0,
    sinr = 12.0,
    band = "LTE BAND 1",
    sccCarriers = listOf(LTECarrier(band = "B3", rsrp = -101.0), LTECarrier(band = "B7", rsrp = -104.0)),
)
private val sampleHistory = listOf(0.2f, 0.35f, 0.3f, 0.55f, 0.4f, 0.7f, 0.62f, 0.8f, 0.75f, 0.9f, 0.84f, 1f)
private val sampleTunnels = listOf(
    mapOf("id" to "wireguard", "name" to "WireGuard", "enabled" to true, "supported" to true),
    mapOf("id" to "xray", "name" to "V2Ray", "enabled" to false, "supported" to true),
    mapOf("id" to "l2tp", "name" to "L2TP", "enabled" to false, "supported" to true),
    mapOf("id" to "pptp", "name" to "PPTP", "enabled" to false, "supported" to true),
    mapOf("id" to "gre", "name" to "GRE", "enabled" to false, "supported" to true),
    mapOf("id" to "ipsec", "name" to "IPsec", "enabled" to false, "supported" to true),
)

@Composable
private fun PreviewFrame(content: @Composable () -> Unit) {
    CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Rtl) {
        MaterialTheme(
            colorScheme = com.openu60.openDarkColors().copy(background = DashBg, surface = CardBg),
            typography = Typography().withFont(fontFamilyFor("vazirmatn")),
            content = content,
        )
    }
}
