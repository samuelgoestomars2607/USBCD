package de.samuel.usbcd

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Ausgleich der Ton-Takte ohne Knacken. */
class AudioDriftTest {
    private fun pcm(vararg s: Int): ByteArray {
        val b = ByteArray(s.size * 2)
        s.forEachIndexed { i, v -> b[2 * i] = v.toByte(); b[2 * i + 1] = (v shr 8).toByte() }
        return b
    }

    private fun samples(b: ByteArray) = IntArray(b.size / 2) {
        (b[2 * it].toInt() and 0xFF) or (b[2 * it + 1].toInt() shl 8)
    }

    @Test
    fun resampleKeepsEndsAndLevel() {
        val src = pcm(*IntArray(480) { 1000 })
        for (n in listOf(478, 480, 482)) {
            val out = samples(Drift.resample(src, 480, 1, n))
            assertEquals(n, out.size)
            assertTrue(out.all { it == 1000 })
        }
        val ramp = samples(Drift.resample(pcm(0, 1000, 2000, 3000), 4, 1, 7))
        assertEquals(0, ramp.first())
        assertEquals(3000, ramp.last())
        assertTrue(ramp.toList() == ramp.sorted())
        // Stereo: Kanäle bleiben getrennt
        val st = samples(Drift.resample(pcm(-100, 100, -100, 100, -100, 100), 3, 2, 4))
        assertTrue(st.filterIndexed { i, _ -> i % 2 == 0 }.all { it == -100 })
        assertTrue(st.filterIndexed { i, _ -> i % 2 == 1 }.all { it == 100 })
    }

    @Test
    fun correctsOnlyOutsideTargetBand() {
        val d = Drift()
        val chunk = ByteArray(240 * 4)
        assertNull(d.adjust(chunk, 240, 2, 40)) // im Zielbereich: unverändert
        // zu voll: über viele Stücke genau 0,5 % weniger Frames
        var frames = 0
        repeat(100) { frames += (d.adjust(chunk, 240, 2, 90)?.size ?: (240 * 4)) / 4 }
        assertTrue(frames in 24000 - 121..24000 - 119)
        // zwischen 50 und 80 ms bleibt es beim Stauchen (keine Pendelei) …
        var mid = 0
        repeat(10) { mid += (d.adjust(chunk, 240, 2, 60)?.size ?: (240 * 4)) / 4 }
        assertTrue(mid < 2400)
        // … unter 50 ms ist Schluss
        repeat(10) { assertNull(d.adjust(chunk, 240, 2, 45)) }
        // zu leer: dehnen
        var more = 0
        repeat(100) { more += (d.adjust(chunk, 240, 2, 5)?.size ?: (240 * 4)) / 4 }
        assertTrue(more in 24000 + 119..24000 + 121)
    }
}
