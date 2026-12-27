package com.power.phone

import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.RadialGradient
import android.graphics.RectF
import android.graphics.Shader
import android.view.View
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.min
import kotlin.math.sin
import kotlin.math.sqrt

/** The hologram, in Power's colour: a turning sphere of points inside turning rings, moving with the sound. */
class OrbView(context: Context) : View(context) {
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val arc = RectF()
    private var spin = 0f
    private var level = 0f

    /** Points spread evenly over a sphere. */
    private val points = Array(POINTS) { i ->
        val y = 1f - 2f * (i + 0.5f) / POINTS
        val r = sqrt(1f - y * y)
        val a = i * (PI * (3.0 - sqrt(5.0))).toFloat()
        floatArrayOf(r * cos(a), y, r * sin(a))
    }

    override fun onDraw(canvas: Canvas) {
        val x = width / 2f
        val y = height / 2f
        val radius = min(x, y) * 0.96f
        if (radius <= 0) return
        val tint = Screen.tint
        level += (Screen.level - level) * 0.3f
        // Thinking it races; speaking it breathes; otherwise it drifts.
        spin += when (Screen.state) {
            2 -> 0.11f
            3 -> 0.035f
            else -> 0.012f
        }
        val strength = if (Screen.connected) 1f else 0.3f
        val pulse = if (Screen.state == 3) 0.07f + 0.05f * sin(spin * 9f) else level * 0.22f
        fun shade(alpha: Float) = Color.argb((255 * alpha * strength).toInt().coerceIn(0, 255), Color.red(tint), Color.green(tint), Color.blue(tint))

        paint.style = Paint.Style.FILL
        paint.shader = RadialGradient(x, y, radius, intArrayOf(shade(0.45f + pulse), shade(0.1f), 0), floatArrayOf(0f, 0.55f, 1f), Shader.TileMode.CLAMP)
        canvas.drawCircle(x, y, radius, paint)
        paint.shader = null

        val sphere = radius * (0.46f + pulse)
        val sin = sin(spin)
        val cos = cos(spin)
        for (point in points) {
            val px = point[0] * cos - point[2] * sin
            val pz = point[0] * sin + point[2] * cos // toward the viewer when positive
            val near = (pz + 1f) / 2f
            paint.color = shade(0.15f + 0.85f * near * near)
            canvas.drawCircle(x + px * sphere, y + point[1] * sphere, radius * (0.004f + 0.007f * near), paint)
        }

        paint.style = Paint.Style.STROKE
        paint.strokeCap = Paint.Cap.ROUND
        for ((i, ring) in RINGS.withIndex()) {
            val (size, parts, sweep) = ring
            val r = radius * size
            arc.set(x - r, y - r, x + r, y + r)
            paint.strokeWidth = radius * (0.018f - i * 0.004f)
            paint.color = shade(0.9f - i * 0.22f)
            val start = Math.toDegrees(spin.toDouble()).toFloat() * (if (i % 2 == 0) 0.7f else -1.1f) + i * 40f
            for (part in 0 until parts.toInt()) canvas.drawArc(arc, start + part * 360f / parts, sweep, false, paint)
        }
        paint.strokeWidth = radius * 0.006f
        for (tick in 0 until 72) {
            val a = tick * (PI / 36).toFloat() - spin * 0.25f
            val long = tick % 6 == 0
            val inner = radius * if (long) 0.935f else 0.955f
            paint.color = shade(if (long) 0.8f else 0.3f)
            canvas.drawLine(x + cos(a) * inner, y + sin(a) * inner, x + cos(a) * radius * 0.98f, y + sin(a) * radius * 0.98f, paint)
        }
        // Thirty frames a second while linked, ten while not: the orb must not drain the battery.
        postInvalidateDelayed(if (Screen.connected) 33L else 100L)
    }

    private companion object {
        const val POINTS = 260

        /** Radius as a share, number of arcs, degrees of each. */
        val RINGS = listOf(Triple(0.62f, 3f, 82f), Triple(0.74f, 2f, 140f), Triple(0.85f, 5f, 38f))
    }
}
