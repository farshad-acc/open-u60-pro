package com.openu60.feature.link

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.ui.res.stringResource
import com.openu60.R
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
    private val out = File("/opt/cursor/artifacts/previews-v4")

    @Test
    fun linkSuite() {
        captureRoboImage(File(out, "02-link-suite.png")) {
            Frame {
                LinkSuiteBody(
                    status = "health ok · endpoint 1",
                    onHealth = {},
                    onDns = {},
                    onRace = {},
                    onRotate = {},
                    onIran = {},
                    onHome = {},
                    onWizard = {},
                    modifier = Modifier.width(360.dp).background(Color(0xFF070B14)),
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
                    endpoint = "109.125.160.214",
                    onEndpoint = {},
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
                Column(Modifier.width(360.dp).background(Color(0xFF070B14)).padding(16.dp)) {
                    Text(stringResource(R.string.guest_share))
                    Text("Farshad-guest")
                    Text(stringResource(R.string.guest_share_exp))
                }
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
