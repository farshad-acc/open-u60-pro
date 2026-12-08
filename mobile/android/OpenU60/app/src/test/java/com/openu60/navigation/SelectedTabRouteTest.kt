package com.openu60.navigation

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class SelectedTabRouteTest {
    @Test
    fun subScreensStayOnTheirTab() {
        assertEquals("dashboard", selectedTabRoute("dashboard"))
        assertEquals("dashboard", selectedTabRoute("signal"))
        assertEquals("router", selectedTabRoute("router/dual_wifi"))
        assertEquals("router", selectedTabRoute("router/link"))
        assertEquals("router", selectedTabRoute("router/wizard"))
        assertEquals("router", selectedTabRoute("router/wireguard"))
        assertEquals("sms", selectedTabRoute("sms_conversation/555"))
        assertEquals("tools", selectedTabRoute("tools/process_list"))
        assertEquals("tools", selectedTabRoute("clients"))
        assertEquals("settings", selectedTabRoute("settings"))
        assertNull(selectedTabRoute("login"))
    }
}
