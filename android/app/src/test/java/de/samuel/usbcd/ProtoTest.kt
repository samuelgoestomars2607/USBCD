package de.samuel.usbcd

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.DataInputStream
import java.io.DataOutputStream
import java.io.IOException

/** Drahtprotokoll: Kopf, Längengrenze, Überspringen (Gegenstück: host/src/proto.rs). */
class ProtoTest {
    private fun frames(vararg f: Pair<Int, ByteArray>): DataInputStream {
        val bo = ByteArrayOutputStream()
        val out = DataOutputStream(bo)
        for ((t, p) in f) Proto.writeFrame(out, t, p)
        return DataInputStream(ByteArrayInputStream(bo.toByteArray()))
    }

    @Test
    fun headerIsTypeAndBigEndianLength() {
        val bo = ByteArrayOutputStream()
        Proto.writeFrame(DataOutputStream(bo), Proto.T_PONG, byteArrayOf(7, 8, 9))
        assertArrayEquals(byteArrayOf(0x0A, 0, 0, 0, 3, 7, 8, 9), bo.toByteArray())
    }

    @Test
    fun roundTripAndSkip() {
        val inp = frames(Proto.T_VOLUME to ByteArray(1000) { 1 }, Proto.T_PING to byteArrayOf(5, 6))
        val (t1, l1) = Proto.readHeader(inp)
        assertEquals(Proto.T_VOLUME, t1)
        assertEquals(1000, l1)
        Proto.skip(inp, l1)
        val (t2, l2) = Proto.readHeader(inp)
        assertEquals(Proto.T_PING, t2)
        val b = ByteArray(l2)
        inp.readFully(b)
        assertArrayEquals(byteArrayOf(5, 6), b)
    }

    @Test
    fun lengthLimitIsEnforced() {
        // vor der Anmeldung höchstens 4096 Byte
        assertThrows(IOException::class.java) {
            Proto.readHeader(frames(Proto.T_AUTH to ByteArray(4097)), 4096)
        }
        // negative Länge (oberstes Bit gesetzt)
        val bad = DataInputStream(ByteArrayInputStream(byteArrayOf(3, 0x80.toByte(), 0, 0, 0)))
        assertThrows(IOException::class.java) { Proto.readHeader(bad) }
    }
}
