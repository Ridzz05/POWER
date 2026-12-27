package com.power.phone

import android.animation.ValueAnimator
import android.app.Dialog
import android.content.Context
import android.graphics.Canvas
import android.graphics.ColorFilter
import android.graphics.DashPathEffect
import android.graphics.Outline
import android.graphics.Paint
import android.graphics.Path
import android.graphics.PathMeasure
import android.graphics.PixelFormat
import android.graphics.Rect
import android.graphics.drawable.Drawable
import android.view.View
import android.view.ViewGroup
import android.view.WindowManager
import android.widget.ScrollView
import kotlin.math.PI
import kotlin.math.min

/** A dialog in the hologram's broken ring, which closes, as around the buttons, once what it asks for is there. */
class Panel(context: Context, content: View) : Dialog(context, R.style.PowerDialog) {
    private val dp = context.resources.displayMetrics.density
    private val ring = Ring(dp, context.getColor(R.color.panel))
    private var closing: ValueAnimator? = null

    var whole = false
        set(value) {
            if (field != value) draw(if (value) 1f else 0f)
            field = value
        }

    init {
        // Large text or a keyboard in landscape leaves less room than it needs.
        val body = ScrollView(context).apply {
            background = ring
            clipToOutline = true
            isVerticalScrollBarEnabled = false
            addView(content)
        }
        setContentView(body)
        window!!.setLayout(min(context.resources.displayMetrics.widthPixels - (48 * dp).toInt(), (400 * dp).toInt()), ViewGroup.LayoutParams.WRAP_CONTENT)
        @Suppress("DEPRECATION") // the replacement does not resize a dialog
        window!!.setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE)
        setOnShowListener {
            ring.closed = -1f
            draw(0f)
            body.alpha = 0f
            body.translationY = 12 * dp
            body.animate().alpha(1f).translationY(0f).setDuration(350).setInterpolator(RingButton.OUT).start()
        }
    }

    private fun draw(goal: Float) {
        closing?.cancel()
        closing = ValueAnimator.ofFloat(ring.closed, goal).apply {
            duration = 500
            interpolator = RingButton.OUT
            addUpdateListener { ring.closed = it.animatedValue as Float }
            start()
        }
    }

    private class Ring(private val dp: Float, private val fill: Int) : Drawable() {
        /** -1: nothing, 0: an arc around two corners, 1: all the way round. */
        var closed = -1f
            set(value) {
                field = value
                invalidateSelf()
            }
        private val round = 24 * dp
        private val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply { strokeWidth = 1.5f * dp }
        private val edge = Path()
        private var half = 0f
        private var corner = 0f

        override fun onBoundsChange(bounds: Rect) {
            val (l, t, r, b) = listOf(bounds.left + dp, bounds.top + dp, bounds.right - dp, bounds.bottom - dp)
            val d = 2 * round
            // Clockwise from the middle of the left side, so that the first corner is the upper left one.
            edge.rewind()
            edge.moveTo(l, (t + b) / 2)
            edge.arcTo(l, t, l + d, t + d, 180f, 90f, false)
            edge.arcTo(r - d, t, r, t + d, 270f, 90f, false)
            edge.arcTo(r - d, b - d, r, b, 0f, 90f, false)
            edge.arcTo(l, b - d, l + d, b, 90f, 90f, false)
            edge.close()
            half = PathMeasure(edge, false).length / 2
            corner = (b - t) / 2 - round + (PI / 4 * round).toFloat()
        }

        override fun draw(canvas: Canvas) {
            paint.pathEffect = null
            paint.style = Paint.Style.FILL
            paint.color = fill
            canvas.drawPath(edge, paint)
            val drawn = half * if (closed < 0) 0.28f * (1 + closed) else 0.28f + 0.72f * closed
            if (drawn < 1) return
            paint.style = Paint.Style.STROKE
            paint.color = RingButton.blend(RingButton.blend(android.graphics.Color.BLACK, Screen.tint, 0.6f), Screen.tint, closed.coerceAtLeast(0f))
            if (drawn < half - 1) paint.pathEffect = DashPathEffect(floatArrayOf(drawn, half - drawn), half + drawn / 2 - corner)
            canvas.drawPath(edge, paint)
        }

        override fun getOutline(outline: Outline) = outline.setRoundRect(bounds, round)
        override fun setAlpha(alpha: Int) {}
        override fun setColorFilter(filter: ColorFilter?) {}
        @Deprecated("Deprecated in Java")
        override fun getOpacity() = PixelFormat.TRANSLUCENT
    }
}
