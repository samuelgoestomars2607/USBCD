package de.samuel.usbcd

import kotlin.math.roundToInt

/** Zero aspect fills the viewport. Otherwise center an inscribed rectangle. */
internal fun videoSize(width: Int, height: Int, aspect: Double): Pair<Int, Int> {
    if (!aspect.isFinite() || aspect <= 0) return width to height
    val w = (height * aspect).roundToInt().coerceIn(1, width)
    val h = (width / aspect).roundToInt().coerceIn(1, height)
    return w to h
}
