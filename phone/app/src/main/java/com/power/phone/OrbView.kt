package com.power.phone

import android.animation.ValueAnimator
import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Color
import android.opengl.GLES20.*
import android.opengl.GLSurfaceView
import android.view.MotionEvent
import android.view.VelocityTracker
import java.nio.ByteBuffer
import java.nio.ByteOrder
import javax.microedition.khronos.egl.EGLConfig
import javax.microedition.khronos.opengles.GL10
import kotlin.math.abs
import kotlin.math.exp
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sin

/**
 * Power's hologram behind the whole screen: the desktop's own, drawn by the shader it shares with the settings page.
 * It is also the splash screen: data rushes into a point of light, the hologram writes itself around the viewer, then
 * draws back to its place and locks.
 */
@SuppressLint("ViewConstructor")
class OrbView(context: Context, waking: Boolean) : GLSurfaceView(context), GLSurfaceView.Renderer {
    /** Faint and bright light, as TINTS in hologram.rs, and the colour of words that go with them. */
    private class Tint(val faint: FloatArray, val vivid: FloatArray, val accent: Int = Color.rgb(
        ((faint[0] + vivid[0]) * 127.5f).toInt(), ((faint[1] + vivid[1]) * 127.5f).toInt(), ((faint[2] + vivid[2]) * 127.5f).toInt(),
    ))

    /** How it behaves, as in widget.rs. */
    private class Mood(var spin: Float, var pulse: Float, var bright: Float, var gather: Float) {
        fun ease(to: Mood, by: Float) {
            spin += (to.spin - spin) * by
            pulse += (to.pulse - pulse) * by
            bright += (to.bright - bright) * by
            gather += (to.gather - gather) * by
        }
    }

    /** Where it belongs, in pixels from the top left; set once the screen is laid out. */
    @Volatile var place: FloatArray? = null
    /** Called once, when the first picture is on its way to the screen. */
    @Volatile var drawn: (() -> Unit)? = null
    /** Stay a point of light while Android's own splash screen, the same point, is still on top. */
    @Volatile var covered = false
    /** Called once, when the hologram is whole and its arcs lock. */
    @Volatile var locked: (() -> Unit)? = null
    /** A touch while it wakes: get on with it. */
    @Volatile var hurry = false

    /** "Remove animations" in Android's settings: no waking, and it only turns slowly. */
    private val calm = !ValueAnimator.areAnimatorsEnabled()
    private val density = resources.displayMetrics.density
    private var wake = if (waking && !calm) 0f else 1f
    private var settled = if (waking && !calm) 0f else 1f // from the middle of the screen to its place

    // Turned by hand, in radians; the speed is what the finger left it with.
    @Volatile private var turnX = 0f
    @Volatile private var turnY = 0f
    @Volatile private var speedX = 0f
    @Volatile private var speedY = 0f
    @Volatile private var held = false
    private val tracker = VelocityTracker.obtain()
    private var fingerX = 0f
    private var fingerY = 0f

    private val mood = if (wake < 1f) Mood(2.2f, 2.4f, 1.25f, 0f) else Mood(0.08f, 0.15f, 0.5f, 0.3f)
    private var angle = 0f
    private var flow = 0f
    private var time = 0f
    private var level = 0f
    private var last = 0L
    private var wave = 9f
    private var colour = Screen.tint
    private var tint = nearest(colour)
    private var faintBefore = tint.faint
    private var vividBefore = tint.vivid
    private var linked = Screen.connected
    private var asked = Screen.heard

    private var wide = 0
    private var high = 0
    private val texture = IntArray(1)
    private val target = IntArray(1)
    private lateinit var lines: Shape
    private lateinit var points: Shape
    private lateinit var paint: Shape

    init {
        setEGLContextClientVersion(2)
        setEGLConfigChooser(8, 8, 8, 0, 0, 0)
        preserveEGLContextOnPause = true
        setRenderer(this)
    }

    /** One program and what it draws. */
    private class Shape(parts: Map<String, String>, name: String, data: FloatArray, private val layout: List<Pair<String, Int>>) {
        private val program = glCreateProgram()
        private val buffer = IntArray(1)
        private val stride = layout.sumOf { it.second }
        private val count = data.size / stride
        private val places = HashMap<String, Int>()
        private val attributes: IntArray

        init {
            for ((kind, end) in listOf(GL_VERTEX_SHADER to ".vert", GL_FRAGMENT_SHADER to ".frag")) {
                val shader = glCreateShader(kind)
                glShaderSource(shader, parts["common"] + (if (kind == GL_VERTEX_SHADER) parts["space"] else "") + parts[name + end])
                glCompileShader(shader)
                val ok = IntArray(1)
                glGetShaderiv(shader, GL_COMPILE_STATUS, ok, 0)
                check(ok[0] != 0) { "$name$end: ${glGetShaderInfoLog(shader)}" }
                glAttachShader(program, shader)
            }
            glLinkProgram(program)
            attributes = IntArray(layout.size) { glGetAttribLocation(program, layout[it].first) }
            val bytes = ByteBuffer.allocateDirect(data.size * 4).order(ByteOrder.nativeOrder()).asFloatBuffer().put(data)
            bytes.position(0)
            glGenBuffers(1, buffer, 0)
            glBindBuffer(GL_ARRAY_BUFFER, buffer[0])
            glBufferData(GL_ARRAY_BUFFER, data.size * 4, bytes, GL_STATIC_DRAW)
        }

        private fun at(name: String) = places.getOrPut(name) { glGetUniformLocation(program, name) }
        fun use() = glUseProgram(program)
        fun set(name: String, a: Float) = glUniform1f(at(name), a)
        fun set(name: String, a: Float, b: Float) = glUniform2f(at(name), a, b)
        fun set(name: String, rgb: FloatArray) = glUniform3fv(at(name), 1, rgb, 0)

        fun draw(mode: Int) {
            glBindBuffer(GL_ARRAY_BUFFER, buffer[0])
            var offset = 0
            for (i in attributes.indices) {
                glEnableVertexAttribArray(attributes[i])
                glVertexAttribPointer(attributes[i], layout[i].second, GL_FLOAT, false, stride * 4, offset * 4)
                offset += layout[i].second
            }
            glDrawArrays(mode, 0, count)
            for (attribute in attributes) glDisableVertexAttribArray(attribute)
        }
    }

    override fun onSurfaceCreated(gl: GL10?, config: EGLConfig?) {
        val source = context.assets.open("hologram.glsl").bufferedReader().use { it.readText() }
        val parts = source.split("//@ ").drop(1).associate { it.substringBefore('\n').trim() to it.substringAfter('\n') }
        lines = Shape(parts, "line", Geometry.lines, listOf("a_from" to 3, "a_to" to 3, "a_trace" to 4, "a_place" to 4))
        points = Shape(parts, "point", Geometry.points, listOf("a_from" to 3, "a_trace" to 4))
        paint = Shape(parts, "colour", floatArrayOf(-1f, -1f, 0f, 3f, -1f, 0f, -1f, 3f, 0f), listOf("a_from" to 3))
        glDisable(GL_DITHER)
        glBlendFunc(GL_ONE, GL_ONE_MINUS_SRC_COLOR)
        last = 0
        // A new context starts with nothing: names from the old one mean nothing here.
        texture[0] = 0
        target[0] = 0
    }

    override fun onSurfaceChanged(gl: GL10?, width: Int, height: Int) {
        wide = width
        high = height
        // This is called again each time the app comes back; what was made before is replaced.
        glDeleteTextures(1, texture, 0)
        glDeleteFramebuffers(1, target, 0)
        glGenTextures(1, texture, 0)
        glBindTexture(GL_TEXTURE_2D, texture[0])
        glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, width, height, 0, GL_RGBA, GL_UNSIGNED_BYTE, null)
        for (filter in listOf(GL_TEXTURE_MIN_FILTER, GL_TEXTURE_MAG_FILTER)) glTexParameteri(GL_TEXTURE_2D, filter, GL_LINEAR)
        for (wrap in listOf(GL_TEXTURE_WRAP_S, GL_TEXTURE_WRAP_T)) glTexParameteri(GL_TEXTURE_2D, wrap, GL_CLAMP_TO_EDGE)
        glGenFramebuffers(1, target, 0)
        glBindFramebuffer(GL_FRAMEBUFFER, target[0])
        glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, texture[0], 0)
    }

    private fun near(rate: Float, seconds: Float) = 1f - exp(-rate * seconds)

    /** Move everything on by the time since the last picture, whatever the display's rate is. */
    private fun advance(seconds: Float) {
        val state = Screen.state
        if (wake > 0.8f) mood.ease(if (Screen.connected) MOODS[state.coerceIn(0, 3)] else if (Screen.running) SEEKING else LOST, near(if (wake < 1f) 2f else 5f, seconds))
        // Power's own voice is known only when it plays here; played at the PC, it is imitated.
        val loud = when {
            state != 3 -> Screen.level * (if (state == 0) 0.3f else 1f)
            Screen.voice >= 0 -> Screen.voice
            else -> max(0f, sin(time * 8.3f) * sin(time * 3.1f + 1) + 0.25f) * 0.5f
        }
        level += ((if (calm) 0f else loud) - level) * near(if (loud > level) 25f else 7f, seconds)

        // A ring of light leaves the core when the link is made, a request was heard, or the colour changes.
        val new = Screen.tint
        if (new != colour) {
            val gone = min(1f, wave / 1.3f)
            faintBefore = FloatArray(3) { faintBefore[it] + (tint.faint[it] - faintBefore[it]) * gone }
            vividBefore = FloatArray(3) { vividBefore[it] + (tint.vivid[it] - vividBefore[it]) * gone }
            colour = new
            tint = nearest(new)
            wave = 0f
        } else if (Screen.connected && !linked || Screen.heard.isNotEmpty() && Screen.heard != asked) {
            faintBefore = tint.faint
            vividBefore = tint.vivid
            wave = 0f
        }
        linked = Screen.connected
        asked = Screen.heard
        wave = if (calm) 9f else min(9f, wave + seconds * 1.9f)

        val pace = if (calm) 0.15f else 1f
        time += seconds * pace
        angle += mood.spin * seconds * pace
        flow += mood.pulse * seconds * pace
        if (!covered && wake < 1f) {
            val before = wake
            wake = min(1f, wake + seconds / WAKING * (if (hurry) 4f else 1f))
            if (before < 0.9f && wake >= 0.9f) {
                wave = 0f
                locked?.let { post(it) }
            }
        }
        if (wake > 0.62f) settled += (1f - settled) * near(if (wake < 1f) 3.2f else 6f, seconds)
        if (!held) {
            turnX += speedX * seconds
            turnY += speedY * seconds
            turnY -= turnY * near(1.5f, seconds) // it rights itself
            speedX *= exp(-2.2f * seconds)
            speedY *= exp(-2.2f * seconds)
        }
        turnY = turnY.coerceIn(-1.1f, 1.1f)
    }

    override fun onDrawFrame(gl: GL10?) {
        val now = System.nanoTime()
        advance(if (last == 0L) 0f else min(0.1f, (now - last) / 1e9f))
        last = now
        val middle = min(wide, high) * 0.6f // wider than the screen: the viewer is inside it
        val (x, y, radius) = place ?: floatArrayOf(wide / 2f, high / 2f, middle)
        val centreX = wide / 2f + (x - wide / 2f) * settled
        val centreY = high / 2f + (y - high / 2f) * settled
        val size = middle + (radius - middle) * settled

        glViewport(0, 0, wide, high)
        glBindFramebuffer(GL_FRAMEBUFFER, target[0])
        glClearColor(0f, 0f, 0f, 0f)
        glClear(GL_COLOR_BUFFER_BIT)
        glEnable(GL_BLEND)
        for (shape in shapes()) {
            shape.use()
            if (shape === paint) {
                glBindFramebuffer(GL_FRAMEBUFFER, 0)
                glDisable(GL_BLEND)
                shape.set("u_faint", tint.faint)
                shape.set("u_vivid", tint.vivid)
                shape.set("u_faint_old", faintBefore)
                shape.set("u_vivid_old", vividBefore)
            }
            shape.set("u_size", wide.toFloat(), high.toFloat())
            shape.set("u_centre", centreX, high - centreY)
            shape.set("u_turn", turnX, turnY)
            shape.set("u_radius", size)
            shape.set("u_dense", density)
            shape.set("u_time", time)
            shape.set("u_level", level)
            shape.set("u_bright", mood.bright)
            shape.set("u_gather", mood.gather)
            shape.set("u_angle", angle)
            shape.set("u_flow", flow)
            shape.set("u_wake", wake)
            shape.set("u_wave", wave)
            shape.draw(if (shape === points) GL_POINTS else GL_TRIANGLES)
        }
        drawn?.let { drawn = null; post(it) }
    }

    private var all: Array<Shape>? = null
    private fun shapes() = all?.takeIf { it[0] === lines } ?: arrayOf(lines, points, paint).also { all = it }

    @SuppressLint("ClickableViewAccessibility") // turning it is only for pleasure; there is nothing to click
    override fun onTouchEvent(event: MotionEvent): Boolean {
        val reach = place?.get(2) ?: return false
        tracker.addMovement(event)
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                held = true
                if (wake < 1f) hurry = true
                speedX = 0f
                speedY = 0f
            }
            MotionEvent.ACTION_MOVE -> {
                turnX += (event.x - fingerX) / reach
                turnY += (event.y - fingerY) / reach
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                tracker.computeCurrentVelocity(1000)
                speedX = (tracker.xVelocity / reach).coerceIn(-12f, 12f)
                speedY = (tracker.yVelocity / reach).coerceIn(-12f, 12f)
                tracker.clear()
                held = false
            }
        }
        fingerX = event.x
        fingerY = event.y
        return true
    }

    companion object {
        /** Seconds from a point of light to the whole hologram. */
        const val WAKING = 2.6f

        private val MOODS = arrayOf(
            Mood(0.16f, 0.3f, 0.75f, 0f), Mood(0.3f, 0.7f, 0.95f, 0.05f), Mood(1.9f, 2.6f, 1f, 0.14f), Mood(0.55f, 1.1f, 1.1f, 0f),
        )
        private val SEEKING = Mood(1.1f, 1.6f, 0.55f, 0.35f)
        private val LOST = Mood(0.1f, 0.2f, 0.5f, 0.3f)

        private val TINTS = listOf(
            Tint(floatArrayOf(1f, 0.36f, 0.04f), floatArrayOf(1f, 0.9f, 0.55f), Prefs.GOLD),
            Tint(floatArrayOf(0.05f, 0.45f, 1f), floatArrayOf(0.6f, 0.92f, 1f)),
            Tint(floatArrayOf(1f, 0.12f, 0.08f), floatArrayOf(1f, 0.6f, 0.45f)),
            Tint(floatArrayOf(0.05f, 0.8f, 0.3f), floatArrayOf(0.65f, 1f, 0.75f)),
            Tint(floatArrayOf(0.6f, 0.2f, 1f), floatArrayOf(0.9f, 0.72f, 1f)),
            Tint(floatArrayOf(0.6f, 0.66f, 0.76f), floatArrayOf(1f, 1f, 1f)),
        )

        /** The PC sends only the colour of its words; this finds the light that goes with it. */
        private fun nearest(colour: Int) = TINTS.minBy {
            abs(Color.red(it.accent) - Color.red(colour)) + abs(Color.green(it.accent) - Color.green(colour)) +
                abs(Color.blue(it.accent) - Color.blue(colour))
        }
    }
}
