package com.power.phone

import android.animation.ValueAnimator
import android.annotation.SuppressLint
import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.view.animation.LinearInterpolator
import android.view.animation.PathInterpolator
import android.widget.ImageView

/** An icon in the hologram's broken ring, which closes when it is on and turns while it is trying. */
@SuppressLint("ViewConstructor", "AppCompatCustomView") // there is no AppCompat here
class RingButton(context: Context, icon: Int, name: String, inset: Int, action: () -> Unit) : ImageView(context) {
    private val dp = resources.displayMetrics.density
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = 1.5f * dp
    }
    private var tint = 0
    private var closed = -1f // 0: two short arcs, 1: a whole ring
    private var turn = 0f
    private var closing: ValueAnimator? = null
    private val turning = ValueAnimator.ofFloat(0f, 360f).apply {
        duration = 1600
        repeatCount = ValueAnimator.INFINITE
        interpolator = LinearInterpolator()
        addUpdateListener { turn = it.animatedValue as Float; invalidate() }
    }

    init {
        setImageResource(icon)
        scaleType = ScaleType.CENTER_INSIDE
        setPadding(inset, inset, inset, inset)
        isClickable = true
        isFocusable = true
        defaultFocusHighlightEnabled = false // a grey square; the ring lights up itself
        contentDescription = name
        setOnClickListener { action() }
    }

    fun paint(colour: Int, on: Boolean, trying: Boolean = false) {
        tint = colour
        isSelected = on
        val goal = if (on && !trying) 1f else 0f
        closing?.cancel()
        if (closed < 0) closed = goal
        closing = ValueAnimator.ofFloat(closed, goal).apply {
            duration = 500
            interpolator = OUT
            addUpdateListener { closed = it.animatedValue as Float; show() }
            start()
        }
        if (trying && !turning.isStarted) turning.start() else if (!trying) turning.cancel()
        show()
    }

    private fun show() {
        imageTintList = ColorStateList.valueOf(blend(DIM, Color.WHITE, if (turning.isStarted) 1f else closed))
        invalidate()
    }

    override fun drawableStateChanged() {
        super.drawableStateChanged()
        val size = if (isPressed) 0.92f else 1f
        animate().scaleX(size).scaleY(size).setDuration(if (isPressed) 90 else 350).setInterpolator(OUT).start()
        invalidate()
    }

    override fun onDetachedFromWindow() {
        turning.cancel()
        super.onDetachedFromWindow()
    }

    override fun onDraw(canvas: Canvas) {
        val edge = 2 * dp
        val shut = closed.coerceAtLeast(0f)
        paint.style = Paint.Style.FILL
        paint.color = tint and 0xffffff or ((if (isPressed || isFocused) 0x40 else (0x1c * shut).toInt()) shl 24)
        canvas.drawOval(edge, edge, width - edge, height - edge, paint)
        paint.style = Paint.Style.STROKE
        paint.color = blend(blend(Color.BLACK, tint, 0.6f), tint, if (turning.isStarted) 1f else shut)
        val sweep = 48f + 132f * shut
        for (half in 0..1) canvas.drawArc(edge, edge, width - edge, height - edge, turn + 200f + 90f * shut + 180f * half, sweep, false, paint)
        super.onDraw(canvas)
    }

    companion object {
        val DIM = Color.rgb(146, 154, 165)
        /** Quick to start and slow to settle, as everything here moves. */
        val OUT = PathInterpolator(0.16f, 1f, 0.3f, 1f)

        fun blend(a: Int, b: Int, t: Float): Int {
            fun part(of: (Int) -> Int) = (of(a) + (of(b) - of(a)) * t).toInt()
            return Color.rgb(part(Color::red), part(Color::green), part(Color::blue))
        }
    }
}
