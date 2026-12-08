package com.openu60.navigation

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

private val TOOL_ROUTES = setOf(
    "device_info",
    "clients",
    "band_lock",
    "enable_adb",
    "config_tool",
)

/** Tab that owns this NavController route, or null when the bar should hide. */
fun selectedTabRoute(route: String?): String? {
    val path = route?.substringBefore('?') ?: return null
    return when {
        path == "dashboard" || path == "signal" -> "dashboard"
        path == "sms" || path.startsWith("sms_") || path.startsWith("sms/") -> "sms"
        path == "router" || path.startsWith("router/") || path.startsWith("stock") -> "router"
        path == "tools" || path.startsWith("tools/") || path in TOOL_ROUTES -> "tools"
        path == "settings" -> "settings"
        else -> null
    }
}

private val Cyan = Color(0xFF2EE6C8)
private val Muted = Color(0xFF6B7C96)
private val Bar = Color(0xFF0A101C)

@Composable
fun OpenBottomBar(
    selectedRoute: String?,
    onSelect: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier
            .fillMaxWidth()
            .background(Brush.verticalGradient(listOf(Color(0x000F1624), Color(0xEB0A101C), Bar)))
            .windowInsetsPadding(WindowInsets.navigationBars)
            .height(64.dp)
            .padding(bottom = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        bottomNavItems.forEach { item ->
            val selected = selectedRoute == item.screen.route
            val tint = if (selected) Cyan else Muted
            Column(
                Modifier
                    .weight(1f)
                    .clickable { onSelect(item.screen.route) }
                    .padding(vertical = 4.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Icon(item.icon, contentDescription = stringResource(item.labelRes), tint = tint)
                Text(
                    stringResource(item.labelRes),
                    color = tint,
                    fontSize = 10.sp,
                    fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium,
                )
            }
        }
    }
}
