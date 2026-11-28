package de.samuel.usbcd

import org.junit.Assert.assertTrue
import org.junit.Test

class CrashLogTest {
    @Test
    fun reportIsShortAndReadable() {
        val e = IllegalStateException("kaputt")
        // Mitte des 1. Januar 1971 (UTC) – in jeder Zeitzone noch derselbe Tag
        val r = CrashLog.format(365L * 86_400_000 + 43_200_000, "main", e)
        assertTrue(r.startsWith("1971-01-01"))
        assertTrue(r.contains("Thread main"))
        assertTrue(r.contains("java.lang.IllegalStateException: kaputt"))
        assertTrue(r.lines().size <= 16)
        // sehr lange Meldungen werden gekürzt
        assertTrue(CrashLog.format(0, "x", RuntimeException("a".repeat(10000))).length <= 3000)
    }
}
