package de.samuel.usbcd

import org.junit.Assert.assertEquals
import org.junit.Test

class BrightnessTest {
    @Test
    fun deviceModeRemovesOverride() {
        assertEquals(-1f, Brightness.windowOverride(-1f), 0f)
    }

    @Test
    fun presetsClampAndNonFiniteDefaultsToFull() {
        for (value in floatArrayOf(0.05f, 0.1f, 0.25f, 0.5f, 0.75f, 1f)) {
            assertEquals(value, Brightness.windowOverride(value), 0f)
        }
        assertEquals(0.05f, Brightness.windowOverride(0f), 0f)
        assertEquals(1f, Brightness.windowOverride(2f), 0f)
        assertEquals(1f, Brightness.windowOverride(Float.NaN), 0f)
        assertEquals(1f, Brightness.windowOverride(Float.POSITIVE_INFINITY), 0f)
    }
}
