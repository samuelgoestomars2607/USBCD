package de.samuel.usbcd

import org.junit.Assert.assertEquals
import org.junit.Test

class VideoSizeTest {
    @Test fun tabS9() {
        assertEquals(2560 to 1600, videoSize(2560, 1600, 0.0))
        assertEquals(2560 to 1600, videoSize(2560, 1600, 1680.0 / 1050))
        assertEquals(2560 to 1440, videoSize(2560, 1600, 1920.0 / 1080))
        assertEquals(1728 to 1080, videoSize(1920, 1080, 1.6))
    }
}
