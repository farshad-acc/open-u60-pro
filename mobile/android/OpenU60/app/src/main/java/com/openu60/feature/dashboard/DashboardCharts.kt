package com.openu60.feature.dashboard

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

internal val DashBg = Color(0xFF070B14)
internal val CardBg = Color(0xE6141C2C)
internal val Cyan = Color(0xFF2EE6C8)
internal val Cyan2 = Color(0xFF7CF4E0)
internal val Green = Color(0xFF3DDC97)
internal val Amber = Color(0xFFF5B942)
internal val Blue = Color(0xFF6EA0FF)
internal val Red = Color(0xFFFF4D6D)
internal val TextC = Color(0xFFF3F6FB)
internal val Muted = Color(0xFF8B9BB4)
internal val Muted2 = Color(0xFF6B7C96)

@Composable
internal fun ArcGauge(
    fraction: Float,
    value: String,
    caption: String,
    color: Color,
    modifier: Modifier = Modifier,
) {
    val sweep = (fraction.coerceIn(0f, 1f) * 180f)
    Column(modifier, horizontalAlignment = Alignment.CenterHorizontally) {
        Box(Modifier.fillMaxWidth().height(58.dp)) {
            Canvas(Modifier.fillMaxSize()) {
                val stroke = 10.dp.toPx()
                val diameter = size.width - stroke
                val topLeft = Offset(stroke / 2f, stroke / 2f)
                val oval = Size(diameter, diameter)
                val track = Color.White.copy(alpha = 0.08f)
                drawArc(track, 180f, 180f, false, topLeft, oval, style = Stroke(stroke, cap = StrokeCap.Round))
                if (sweep > 0f) {
                    drawArc(color, 180f, sweep, false, topLeft, oval, style = Stroke(stroke, cap = StrokeCap.Round))
                }
            }
            Text(
                value,
                color = TextC,
                fontWeight = FontWeight.Bold,
                fontSize = 14.sp,
                textAlign = TextAlign.Center,
                modifier = Modifier.align(Alignment.BottomCenter),
            )
        }
        Text(caption, color = Muted, fontSize = 10.sp, textAlign = TextAlign.Center)
    }
}

@Composable
internal fun SpeedSparkline(samples: List<Float>, modifier: Modifier = Modifier) {
    val points = if (samples.size >= 2) samples else listOf(0f, samples.firstOrNull() ?: 0f)
    Canvas(modifier.fillMaxWidth().height(44.dp)) {
        val min = points.min()
        val max = points.max().coerceAtLeast(min + 0.001f)
        val path = Path()
        points.forEachIndexed { index, sample ->
            val x = index / points.lastIndex.toFloat() * size.width
            val y = size.height - ((sample - min) / (max - min)) * (size.height - 8f) - 4f
            if (index == 0) path.moveTo(x, y) else path.lineTo(x, y)
        }
        val fill = Path().apply {
            addPath(path)
            lineTo(size.width, size.height)
            lineTo(0f, size.height)
            close()
        }
        drawPath(fill, Brush.verticalGradient(listOf(Cyan.copy(alpha = 0.45f), Color.Transparent)))
        drawPath(path, Cyan2, style = Stroke(width = 2.dp.toPx(), cap = StrokeCap.Round))
    }
}

@Composable
internal fun UsageRing(fraction: Float, center: String, caption: String, modifier: Modifier = Modifier) {
    val sweep = fraction.coerceIn(0f, 1f) * 360f
    Box(modifier.size(118.dp), contentAlignment = Alignment.Center) {
        Canvas(Modifier.fillMaxSize()) {
            val stroke = 10.dp.toPx()
            val diameter = size.minDimension - stroke
            val topLeft = Offset(stroke / 2f, stroke / 2f)
            val oval = Size(diameter, diameter)
            drawArc(Color.White.copy(alpha = 0.08f), 0f, 360f, false, topLeft, oval, style = Stroke(stroke))
            if (sweep > 0f) {
                drawArc(
                    Brush.linearGradient(listOf(Cyan, Green)),
                    -90f,
                    sweep,
                    false,
                    topLeft,
                    oval,
                    style = Stroke(stroke, cap = StrokeCap.Round),
                )
            }
        }
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            Text(center, color = TextC, fontWeight = FontWeight.Bold, fontSize = 16.sp, textAlign = TextAlign.Center)
            Text(caption, color = Muted, fontSize = 10.sp, textAlign = TextAlign.Center)
        }
    }
}
