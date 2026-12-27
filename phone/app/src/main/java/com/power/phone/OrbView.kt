package com.power.phone

import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.RadialGradient
import android.graphics.RectF
import android.graphics.Shader
import android.view.View
import kotlin.math.min
import kotlin.math.sin

/** The orb: rings that turn, faster while Power thinks, and a core that moves with the sound. */
class OrbView(context: Context) : View(context) {
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val arc = RectF()
    private var turn = 0f
    private var level = 0f

    override fun onDraw(canvas: Canvas) {
        val x = width / 2f
        val y = height / 2f
        val radius = min(x, y) * 0.9f
        level += (Screen.level - level) * 0.25f
        turn += if (Screen.state == 2) 10f else 1.6f
        val strength = if (Screen.connected) 255 else 70
        val speaking = if (Screen.state == 3) 0.12f + 0.08f * sin(turn / 3f) else level * 0.35f

        paint.style = Paint.Style.FILL
        val core = radius * (0.34f + speaking)
        paint.shader = RadialGradient(x, y, core, intArrayOf(Color.argb(strength, 255, 160, 150), Color.argb(strength, 255, 59, 48), 0), floatArrayOf(0f, 0.5f, 1f), Shader.TileMode.CLAMP)
        canvas.drawCircle(x, y, core, paint)
        paint.shader = null

        paint.style = Paint.Style.STROKE
        paint.color = Color.rgb(255, 59, 48)
        for ((i, size) in listOf(0.56f, 0.74f, 0.94f).withIndex()) {
            val r = radius * size
            paint.strokeWidth = radius * (0.035f - i * 0.008f)
            paint.alpha = strength * (4 - i) / 4
            arc.set(x - r, y - r, x + r, y + r)
            val start = turn * (if (i == 1) -1.4f else 1f) + i * 50f
            for (part in 0 until i + 2) canvas.drawArc(arc, start + part * 360f / (i + 2), 250f / (i + 2), false, paint)
        }
        // Thirty frames a second while linked, ten while not: the orb must not drain the battery.
        postInvalidateDelayed(if (Screen.connected) 33L else 100L)
    }
}
