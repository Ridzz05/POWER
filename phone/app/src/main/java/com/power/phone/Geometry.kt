package com.power.phone

import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin

/** The shape of Power's hologram, as in src/widget/hologram.rs: the same seed gives the same traces. */
object Geometry {
    private const val GRID = 60
    private const val TURN = (PI * 2).toFloat()

    /** Numbers in each vertex of [lines] and of [points]; the shader names them. */
    const val LINE = 14
    const val POINT = 7

    lateinit var lines: FloatArray
        private set
    lateinit var points: FloatArray
        private set

    private var seed = 0
    private fun random(below: Int): Int {
        seed = seed xor (seed shl 13)
        seed = seed xor (seed ushr 17)
        seed = seed xor (seed shl 5)
        return Integer.remainderUnsigned(seed, below)
    }

    private fun sphere(lon: Int, lat: Int): FloatArray {
        val a = lon * TURN / GRID
        val b = lat * TURN / GRID
        return floatArrayOf(cos(b) * sin(a), sin(b), cos(b) * cos(a))
    }

    init {
        seed = 0x9E3779B9.toInt()
        val lines = ArrayList<Float>()
        val points = ArrayList<Float>()

        fun segment(from: FloatArray, to: FloatArray, trace: FloatArray, step: Int, steps: Int) {
            for ((end, side) in listOf(0f to -1f, 0f to 1f, 1f to -1f, 1f to -1f, 0f to 1f, 1f to 1f)) {
                for (part in listOf(from, to, trace, floatArrayOf(end, side, step.toFloat(), steps.toFloat()))) lines += part.asList()
            }
        }

        fun add(path: List<FloatArray>, far: Float, spin: Float, phase: Float) {
            val trace = floatArrayOf(far, spin, phase, 0f)
            for (i in 1 until path.size) segment(path[i - 1], path[i], trace, i - 1, path.size - 1)
            points += path.last().asList() + trace.asList()
        }

        for ((far, spin, traces) in listOf(Triple(1f, 1f, 95), Triple(0.72f, -1.6f, 50), Triple(0.42f, 2.4f, 22))) {
            repeat(traces) {
                var lon = random(GRID)
                var lat = random(23) - 11
                val path = mutableListOf(sphere(lon, lat))
                var along = random(2) == 0
                repeat(2 + random(4)) {
                    val way = random(2) * 2 - 1
                    repeat(1 + random(if (along) 6 else 3)) {
                        if (along) lon += way else lat = (lat + way).coerceIn(-13, 13)
                        path += sphere(lon, lat)
                    }
                    along = !along
                }
                add(path, far, spin, random(1000) / 1000f)
            }
        }
        repeat(16) {
            val lon = random(GRID)
            val end = sphere(lon, random(25) - 12)
            add((2..10).map { i -> FloatArray(3) { end[it] * i / 10f } }, 0.72f, -1.6f, random(1000) / 1000f)
        }
        repeat(260) { i ->
            val far = 0.45f + random(1000) / 1000f * 0.7f
            val lon = random(GRID)
            points += sphere(lon, random(29) - 14).map { it * far } + listOf(1f, 0.6f, (i % 628).toFloat(), 1f)
        }
        // The broken arcs around it: angle, inset, reach.
        val half = PI.toFloat()
        for ((reach, start, length, way) in listOf(
            floatArrayOf(1.2f, 0f, 0.9f, 0.5f), floatArrayOf(1.2f, half, 0.9f, 0.5f),
            floatArrayOf(1.27f, 1.7f, 0.45f, -0.35f), floatArrayOf(1.27f, 4.6f, 0.7f, -0.35f),
        )) {
            fun at(i: Int, inset: Float = 0f) = floatArrayOf(start + length * i / 14, inset, reach)
            val trace = floatArrayOf(start, way, 0f, 1f)
            for (i in 0 until 14) segment(at(i), at(i + 1), trace, i, 14)
            for (i in listOf(0, 14)) segment(at(i), at(i, 0.06f), trace, i, 14)
        }
        // Data that rushes in while it wakes: angle, and how far off it begins.
        repeat(110) { n ->
            segment(floatArrayOf(n * 2.39996f, 0f, 2.6f + n % 7 * 0.35f), FloatArray(3), floatArrayOf(0f, 0f, n * 0.7548777f % 1f, 2f), 0, 1)
        }
        this.lines = lines.toFloatArray()
        this.points = points.toFloatArray()
    }
}
