package com.openu60.feature.link

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import com.github.takahirom.roborazzi.captureRoboImage
import com.openu60.ui.theme.fontFamilyFor
import com.openu60.ui.theme.withFont
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [33], qualifiers = "fa-rIR-w360dp-hdpi")
class LinkPreviewTest {
    private val out = File("/opt/cursor/artifacts/previews-v5")

    @Test
    @Config(sdk = [33], qualifiers = "fa-rIR-w360dp-h2200dp-hdpi")
    fun linkSuite() {
        captureRoboImage(File(out, "02-link-suite.png")) {
            Frame {
                LinkSuiteBody(
                    cards = LinkCards(
                        health = "204",
                        checked = "12:31",
                        dns = listOf("example.com  tunnel 1.1.1.1  carrier 10.10.34.36"),
                        race = listOf("wireguard  42 ms", "vless  88 ms"),
                        endpoints = listOf("109.125.160.214:51820", "vpn.example:443"),
                        active = 0,
                        iran = "2026-12-01",
                        devices = listOf(DeviceRule("phone", "aa:bb:cc:dd:ee:01", "tunnel")),
                    ),
                    onHealth = {},
                    onDns = {},
                    onRace = {},
                    onRotate = {},
                    onIran = {},
                    onHome = {},
                    onWizard = {},
                    modifier = Modifier.width(360.dp).background(LinkBg),
                )
            }
        }
    }

    @Test
    fun wizard() {
        captureRoboImage(File(out, "03-tunnel-wizard.png")) {
            Frame {
                TunnelWizardBody(
                    step = 1,
                    protocol = "wireguard",
                    endpoint = "109.125.160.214",
                    privateKey = "",
                    peerKey = "",
                    result = "204 · via wg-u60",
                    onProtocol = {},
                    onEndpoint = {},
                    onPrivateKey = {},
                    onPeerKey = {},
                    onBack = {},
                    onNext = {},
                    modifier = Modifier.width(360.dp).background(Color(0xFF070B14)),
                )
            }
        }
    }

    @Test
    fun guestShare() {
        captureRoboImage(File(out, "04-guest-share.png")) {
            Frame {
                Column(Modifier.width(360.dp).background(LinkBg).padding(16.dp)) {
                    GuestShareCard("Farshad-guest", "preview-only")
                }
            }
        }
    }

    @Test
    fun signalChart() {
        captureRoboImage(File(out, "05-signal-chart.png")) {
            Frame {
                SignalChartBody(
                    listOf(-110f, -102f, -98f, -95f, -97f, -93f),
                    listOf(4f, 6f, 8f, 11f, 9f, 12f),
                )
            }
        }
    }

    @Test
    fun devices() {
        captureRoboImage(File(out, "06-device-rules.png")) {
            Frame {
                DeviceRulesBody(
                    listOf(
                        DeviceRule("phone", "aa:bb:cc:dd:ee:01", "tunnel"),
                        DeviceRule("laptop", "aa:bb:cc:dd:ee:02", "direct"),
                    ),
                )
            }
        }
    }

    @Test
    fun sta() {
        captureRoboImage(File(out, "07-sta.png")) {
            Frame { StaBody(supported = false, ssid = "") }
        }
    }

    @Test
    fun scheduler() {
        captureRoboImage(File(out, "08-scheduler.png")) {
            Frame {
                SchedulerBody(
                    listOf("Wi-Fi" to "23:00", "Tunnel" to "07:00", "Reboot" to "Sunday"),
                )
            }
        }
    }
}

@Composable
private fun Frame(content: @Composable () -> Unit) {
    CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Rtl) {
        MaterialTheme(
            colorScheme = darkColorScheme(),
            typography = Typography().withFont(fontFamilyFor("vazirmatn")),
            content = content,
        )
    }
}
