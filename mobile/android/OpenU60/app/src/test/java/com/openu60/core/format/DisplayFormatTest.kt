package com.openu60.core.format

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class DisplayFormatTest {
    @Test
    fun bandNamesDoNotPickUpAStrayPrefix() {
        assertTrue(DisplayFormat.bandChip("LTE BAND 1", nr = false).contains("B1"))
        assertFalse(DisplayFormat.bandChip("LTE BAND 1", nr = false).contains("LTE"))
        assertTrue(DisplayFormat.bandChip("nn78", nr = true).contains("n78"))
        assertTrue(DisplayFormat.bandChip("78", nr = true).contains("n78"))
    }

    @Test
    fun signedLevelsStayInLeftToRightOrder() {
        val text = DisplayFormat.dbm(-101)
        assertTrue(text.contains("-101 dBm"))
        assertTrue(text.startsWith("\u2066"))
        assertTrue(DisplayFormat.percent(78).contains("78%"))
    }

    @Test
    fun speedUsesAsciiDigitsAndAUnit() {
        val text = DisplayFormat.speed(6_075_000.0)
        assertTrue(text.contains("Mb/s"))
        assertFalse(text.contains("Kb/s  /"))
        assertEquals("0.0 b/s", DisplayFormat.speed(0.0).removeSurrounding("\u2066", "\u2069"))
    }

    @Test
    fun bytesKeepTheNumberWithTheUnit() {
        val text = DisplayFormat.bytes(269L * 1024 * 1024)
        assertTrue(text.contains("269"))
        assertTrue(text.contains("MB"))
    }
}
