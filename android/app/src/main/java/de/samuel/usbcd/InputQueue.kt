package de.samuel.usbcd

import kotlin.concurrent.withLock

/**
 * Warteschlange für Touch und Stift auf dem Weg zum PC.
 *
 * Kommt der PC nicht hinterher, entfallen zuerst die ältesten reinen Bewegungen.
 * Aufsetzen, Abheben und Tastenwechsel bleiben immer erhalten – sonst bliebe am PC
 * im schlimmsten Fall ein Klick hängen. Nur wenn die Schlange ausschließlich aus
 * solchen Ereignissen besteht (praktisch ausgeschlossen), wächst sie bis zum
 * Doppelten und verwirft danach das Älteste.
 */
class InputQueue(private val capacity: Int) {
    private class Item(val data: ByteArray, val droppable: Boolean)

    private val items = ArrayDeque<Item>()
    private val lock = java.util.concurrent.locks.ReentrantLock()
    private val notEmpty = lock.newCondition()

    fun put(data: ByteArray, droppable: Boolean) {
        lock.withLock {
            if (items.size >= capacity) {
                val i = items.indexOfFirst { it.droppable }
                when {
                    i >= 0 -> items.removeAt(i)
                    droppable -> return // nur wichtige Ereignisse in der Schlange: Bewegung entfällt
                    items.size >= capacity * 2 -> items.removeFirst()
                }
            }
            items.addLast(Item(data, droppable))
            notEmpty.signal()
        }
    }

    /** Wartet auf das nächste Ereignis. */
    fun take(): ByteArray {
        lock.withLock {
            while (items.isEmpty()) notEmpty.await()
            return items.removeFirst().data
        }
    }

    val size: Int get() = lock.withLock { items.size }
}
