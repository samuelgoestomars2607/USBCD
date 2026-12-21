package de.samuel.usbcd

/** -1 entspricht BRIGHTNESS_OVERRIDE_NONE; Prozentwerte bleiben auf 5 bis 100 begrenzt. */
internal object Brightness {
    fun windowOverride(value: Float): Float = when {
        !value.isFinite() -> 1f
        value == -1f -> -1f
        else -> value.coerceIn(0.05f, 1f)
    }
}
