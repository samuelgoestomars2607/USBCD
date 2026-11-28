package de.samuel.usbcd

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.nio.ByteBuffer

/** Touch/Stift: Umrechnung, Nachrichtenformat (host/src/input.rs) und Warteschlange. */
class InputTest {
    @Test
    fun positionsAreClamped() {
        assertEquals(0, InputForwarder.norm(-5f, 100))
        assertEquals(65535, InputForwarder.norm(150f, 100))
        assertEquals(32767, InputForwarder.norm(50f, 100))
        assertTrue(InputForwarder.norm(5f, 0) in 0..65535) // Größe 0: kein Absturz, im Bereich
    }

    @Test
    fun tilt() {
        assertEquals(0 to 0, InputForwarder.tiltXY(0f, 1f))
        // nach rechts geneigt (Richtung +90°): positive X-Neigung, keine Y-Neigung
        val (x, y) = InputForwarder.tiltXY(0.5f, (Math.PI / 2).toFloat())
        assertTrue(x > 20 && y == 0)
        // starke Neigung bleibt im Bereich
        val (x2, y2) = InputForwarder.tiltXY(9f, 2f)
        assertTrue(x2 in -90..90 && y2 in -90..90)
    }

    @Test
    fun penMessage() {
        val b = InputForwarder.penBytes(2 or 4, 100f, 50f, 2f, 0f, 0f, 200, 100)
        assertEquals(10, b.size)
        val bb = ByteBuffer.wrap(b)
        assertEquals(1.toByte(), bb.get())
        assertEquals(6.toByte(), bb.get())
        assertEquals(32767, bb.short.toInt() and 0xFFFF)
        assertEquals(32767, bb.short.toInt() and 0xFFFF)
        assertEquals(1024, bb.short.toInt()) // Druck auf 1 begrenzt
    }

    @Test
    fun sideButtonsIncludeOtherPens() {
        // S Pen, USI/Wacom und zweite Taste zählen alle als Seitentaste
        for (b in listOf(0x20, 0x40, 0x02, 0x04)) {
            assertTrue(InputForwarder.SIDE_BUTTONS and b != 0)
        }
    }

    @Test
    fun queueKeepsPressAndRelease() {
        val q = InputQueue(4)
        q.put(byteArrayOf(1), false) // Aufsetzen
        repeat(10) { q.put(byteArrayOf(2), true) } // Bewegungen
        q.put(byteArrayOf(3), false) // Abheben
        val got = List(q.size) { q.take()[0].toInt() }
        assertEquals(1, got.first())
        assertEquals(3, got.last())
        assertEquals(4, got.size)
    }

    @Test
    fun queueOnlyImportantEvents() {
        val q = InputQueue(2)
        repeat(3) { q.put(byteArrayOf(it.toByte()), false) }
        q.put(byteArrayOf(9), true) // Bewegung entfällt, wichtige bleiben
        assertEquals(3, q.size)
        repeat(3) { q.put(byteArrayOf(5), false) } // höchstens doppelte Größe
        assertEquals(4, q.size)
        assertArrayEquals(byteArrayOf(2), q.take()) // Ältestes entfällt erst dann
    }
}
