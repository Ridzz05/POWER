package com.power.phone

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Test

class GeometryTest {
    /** The same numbers are in the tests of src/widget/hologram.rs. The last point depends on every random number before it. */
    @Test
    fun theShapeIsTheOneOnTheDesktop() {
        val arcs = 4 * 16
        val streaks = 110
        assertEquals(1642, Geometry.lines.size / Geometry.LINE / 6 - arcs - streaks)
        val last = Geometry.points.size - Geometry.POINT
        assertArrayEquals(floatArrayOf(0.119257f, -0.416740f, -0.561059f), Geometry.points.copyOfRange(last, last + 3), 1e-4f)
    }
}
