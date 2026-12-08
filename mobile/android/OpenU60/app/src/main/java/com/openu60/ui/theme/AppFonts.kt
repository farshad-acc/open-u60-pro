package com.openu60.ui.theme

import androidx.compose.material3.Typography
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.font.FontStyle
import com.openu60.R

/**
 * Persian-capable faces. Vazirmatn is the default. Both families are SIL OFL
 * 1.1; the license texts live in third_party/fonts/.
 */
enum class AppFont(val id: String, val label: String, val sample: String) {
    VAZIRMATN("vazirmatn", "Vazirmatn", "وزیرمتن — شبکه و فیلترشکن ۱۲۳"),
    SAHEL("sahel", "Sahel", "ساحل — سلام دنیا ۱۲۳"),
    SYSTEM("system", "System", "System — سلام"),
    ;

    companion object {
        fun fromId(id: String?): AppFont = entries.firstOrNull { it.id == id } ?: VAZIRMATN
    }
}

private val Vazirmatn = FontFamily(
    Font(R.font.vazirmatn_regular, FontWeight.Normal),
    Font(R.font.vazirmatn_medium, FontWeight.Medium),
    Font(R.font.vazirmatn_bold, FontWeight.Bold),
)

private val Sahel = FontFamily(
    Font(R.font.sahel_regular, FontWeight.Normal),
    Font(R.font.sahel_regular, FontWeight.Medium),
    Font(R.font.sahel_bold, FontWeight.Bold),
)

fun fontFamilyFor(id: String?): FontFamily = when (AppFont.fromId(id)) {
    AppFont.VAZIRMATN -> Vazirmatn
    AppFont.SAHEL -> Sahel
    AppFont.SYSTEM -> FontFamily.Default
}

fun Typography.withFont(family: FontFamily): Typography {
    fun TextStyle.face() = copy(fontFamily = family, fontStyle = FontStyle.Normal)
    return copy(
        displayLarge = displayLarge.face(),
        displayMedium = displayMedium.face(),
        displaySmall = displaySmall.face(),
        headlineLarge = headlineLarge.face(),
        headlineMedium = headlineMedium.face(),
        headlineSmall = headlineSmall.face(),
        titleLarge = titleLarge.face(),
        titleMedium = titleMedium.face(),
        titleSmall = titleSmall.face(),
        bodyLarge = bodyLarge.face(),
        bodyMedium = bodyMedium.face(),
        bodySmall = bodySmall.face(),
        labelLarge = labelLarge.face(),
        labelMedium = labelMedium.face(),
        labelSmall = labelSmall.face(),
    )
}
