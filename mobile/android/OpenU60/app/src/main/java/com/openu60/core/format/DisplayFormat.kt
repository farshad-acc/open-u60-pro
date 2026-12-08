package com.openu60.core.format

import java.util.Locale
import kotlin.math.abs
import kotlin.math.pow
import kotlin.math.roundToLong

/**
 * Dashboard text that must stay readable in Persian RTL.
 * Numbers and technical tokens are wrapped in Unicode LTR isolates.
 */
object DisplayFormat {
    private const val LRI = "\u2066"
    private const val PDI = "\u2069"

    fun ltr(text: String): String {
        if (text.isEmpty()) return text
        return "$LRI$text$PDI"
    }

    fun signedNumber(value: Int, unit: String): String = ltr("$value $unit")

    fun dbm(value: Int): String = signedNumber(value, "dBm")

    fun percent(value: Int): String = ltr("$value%")

    /** "LTE BAND 1", "BLTE BAND 1", "nn78", "78" -> "B1" or "n78". */
    fun bandChip(raw: String, nr: Boolean): String {
        val cleaned = raw.trim()
        if (cleaned.isEmpty()) return ""
        val lte = Regex("(?i)lte\\s*band\\s*(\\d+)").find(cleaned)
        if (lte != null) return ltr("B${lte.groupValues[1]}")
        val named = Regex("(?i)^n+(\\d+)$").find(cleaned)
        if (named != null) return ltr("n${named.groupValues[1]}")
        val bee = Regex("(?i)^b(\\d+)$").find(cleaned)
        if (bee != null) return ltr(if (nr) "n${bee.groupValues[1]}" else "B${bee.groupValues[1]}")
        val digits = Regex("^(\\d+)$").find(cleaned)
        if (digits != null) return ltr(if (nr) "n${digits.groupValues[1]}" else "B${digits.groupValues[1]}")
        return ltr(cleaned)
    }

    fun speed(bytesPerSec: Double): String {
        val bits = bytesPerSec * 8.0
        val (value, unit) = when {
            bits >= 1_000_000_000.0 -> bits / 1_000_000_000.0 to "Gb/s"
            bits >= 1_000_000.0 -> bits / 1_000_000.0 to "Mb/s"
            bits >= 1_000.0 -> bits / 1_000.0 to "Kb/s"
            else -> bits to "b/s"
        }
        return ltr(String.format(Locale.US, "%.1f %s", value, unit))
    }

    fun bytes(bytes: Long): String {
        val b = bytes.toDouble()
        val (value, unit) = when {
            b >= 1024.0 * 1024 * 1024 * 1024 -> b / (1024.0 * 1024 * 1024 * 1024) to "TB"
            b >= 1024.0 * 1024 * 1024 -> b / (1024.0 * 1024 * 1024) to "GB"
            b >= 1024.0 * 1024 -> b / (1024.0 * 1024) to "MB"
            b >= 1024.0 -> b / 1024.0 to "KB"
            else -> b to "B"
        }
        val decimals = when {
            abs(value) < 10 -> 2
            abs(value) < 100 -> 1
            else -> 0
        }
        val factor = 10.0.pow(decimals)
        val rounded = (value * factor).roundToLong() / factor
        return ltr(String.format(Locale.US, "%.${decimals}f %s", rounded, unit))
    }
}
