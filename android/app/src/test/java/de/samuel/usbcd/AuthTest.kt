package de.samuel.usbcd

import org.junit.After
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.DataInputStream
import java.io.DataOutputStream
import java.io.PipedInputStream
import java.io.PipedOutputStream

/** Gegenseitige Anmeldung (Gegenstück: host/src/auth.rs, gleiche Prüfwerte). */
class AuthTest {
    private fun hex(b: ByteArray) = b.joinToString("") { "%02x".format(it) }
    private val token = ByteArray(32) { 1 }

    private fun setToken(t: ByteArray?) {
        val f = Auth::class.java.getDeclaredField("token")
        f.isAccessible = true
        f.set(null, t)
    }

    @After
    fun clear() = setToken(null)

    @Test
    fun knownVector() {
        val na = ByteArray(32) { 2 }
        val np = ByteArray(32) { 3 }
        assertEquals(
            "df4ec950c482ab013447495990e812bfe402327668d75f18be995eecb7b8742f",
            hex(Auth.mac(token, "USBCD1 pc", na, np)),
        )
        assertEquals(
            "a12a2c51774ab7e8df0b9a8c1eeb91cf29a4d32ca3df526959340d706fa2dd54",
            hex(Auth.mac(token, "USBCD1 app", na, np)),
        )
    }

    @Test
    fun parseHexIsStrict() {
        assertArrayEquals(token, Auth.parseHex("01".repeat(32)))
        assertNull(Auth.parseHex("01".repeat(31)))
        assertNull(Auth.parseHex("0G".repeat(32)))
        assertNull(Auth.parseHex("AB".repeat(32))) // nur Kleinbuchstaben
    }

    /** Spielt den PC: liest CHALLENGE, schickt AUTH mit dem Tag des Schlüssels [pcKey]. */
    private fun handshake(appKey: ByteArray?, pcKey: ByteArray): Pair<Boolean, ByteArray?> {
        setToken(appKey)
        val toApp = PipedOutputStream()
        val appIn = DataInputStream(PipedInputStream(toApp, 1 shl 16))
        val fromApp = PipedInputStream(1 shl 16)
        val appOut = DataOutputStream(PipedOutputStream(fromApp))
        var ok = false
        val t = Thread { ok = Auth.handshake(appIn, appOut) }.apply { start() }
        val pcIn = DataInputStream(fromApp)
        val pcOut = DataOutputStream(toApp)
        val (type, len) = Proto.readHeader(pcIn)
        assertEquals(Proto.T_CHALLENGE, type)
        val na = ByteArray(len).also { pcIn.readFully(it) }
        val np = ByteArray(32) { 9 }
        Proto.writeFrame(pcOut, Proto.T_AUTH, np + Auth.mac(pcKey, "USBCD1 pc", na, np))
        t.join(5000)
        var reply: ByteArray? = null
        if (ok) {
            val (t2, l2) = Proto.readHeader(pcIn)
            assertEquals(Proto.T_AUTH_OK, t2)
            reply = ByteArray(l2).also { pcIn.readFully(it) }
            assertArrayEquals(Auth.mac(pcKey, "USBCD1 app", na, np), reply)
        }
        return ok to reply
    }

    @Test
    fun acceptsOnlyTheRightSecret() {
        assertTrue(handshake(token, token).first)
        assertFalse(handshake(token, ByteArray(32) { 7 }).first)
        // ohne Geheimnis (App nicht vom PC gestartet) nie annehmen
        assertFalse(handshake(null, token).first)
    }
}
