package de.samuel.usbcd

import android.graphics.SurfaceTexture
import android.hardware.camera2.CameraCharacteristics
import android.hardware.camera2.CameraManager
import android.media.MediaCodec
import android.util.Log
import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.hypot
import kotlin.math.roundToInt

/**
 * Welche Kameras des Geräts als Webcam taugen. Der PC zeigt die Liste im Menü „Kamera für
 * die Webcam“ (host/src/camera.rs); Standard bleibt die Frontkamera.
 *
 * Nicht dabei sind Kameras ohne normales Farbbild: Infrarot (z. B. für die Gesichts-
 * entsperrung), Tiefe (ToF), Schwarzweiß – und sehr kleine Sensoren. Mehrere Rückkameras
 * mit verschiedenen Brennweiten erscheinen einzeln, soweit Android sie Apps einzeln
 * anbietet (viele Geräte zeigen nur eine Rückkamera).
 */
object CameraList {
    const val FRONT = "front"
    const val BACK = "back"

    /** `mm`: Brennweite umgerechnet aufs Kleinbild (26 mm ≈ Hauptkamera), falls bekannt. */
    data class Cam(val id: String, val facing: String, val mm: Int?)

    /** `hidden`: Kameras, die ausgeblendet wurden (nur fürs Log). */
    data class Scan(val cams: List<Cam>, val hidden: Int)

    // Werte aus CameraMetadata – als Zahlen, weil es sie erst in neueren Android-Versionen gibt
    private const val CAP_BACKWARD_COMPATIBLE = 0
    private const val CAP_MONOCHROME = 12 // ab Android 9
    private const val CFA_MONO = 5 // ab Android 10
    private const val CFA_NIR = 6 // ab Android 10: Infrarot

    /** Taugt eine Kamera als Webcam? `maxW`/`maxH`: größtes Videobild, das sie liefert. */
    fun usable(facing: Int?, caps: IntArray?, cfa: Int?, maxW: Int, maxH: Int): Boolean {
        if (facing != CameraCharacteristics.LENS_FACING_FRONT &&
            facing != CameraCharacteristics.LENS_FACING_BACK
        ) return false
        // ohne diese Fähigkeit kein normales Bild (z. B. reine Tiefenkameras)
        if (caps == null || CAP_BACKWARD_COMPATIBLE !in caps) return false
        if (CAP_MONOCHROME in caps) return false
        if (cfa == CFA_MONO || cfa == CFA_NIR) return false
        return maxW.toLong() * maxH >= 640L * 480
    }

    /** Brennweite aufs Kleinbild umgerechnet (Diagonale 43,27 mm); null = unbekannt. */
    fun equivalentMm(focal: Float?, sensorW: Float?, sensorH: Float?): Int? {
        if (focal == null || sensorW == null || sensorH == null) return null
        if (focal <= 0f || sensorW <= 0f || sensorH <= 0f) return null
        val mm = (focal * 43.27 / hypot(sensorW.toDouble(), sensorH.toDouble())).roundToInt()
        return mm.takeIf { it in 5..400 }
    }

    /** Vorn zuerst, dann hinten; jeweils von der kürzesten Brennweite an. */
    fun sorted(cams: List<Cam>): List<Cam> =
        cams.sortedWith(compareBy<Cam>({ it.facing != FRONT }, { it.mm ?: Int.MAX_VALUE }))

    /** Die gewünschte Kamera, sonst die (erste) Frontkamera; null = keine passende. */
    fun pick(cams: List<Cam>, wanted: String?): Cam? =
        cams.firstOrNull { it.id == wanted } ?: cams.firstOrNull { it.facing == FRONT }

    /**
     * Wie weit der PC das Bild drehen muss, damit es aufrecht steht. `display`: Drehung des
     * Displays in Grad. Frontkameras sind gespiegelt eingebaut – daher das andere Vorzeichen.
     */
    fun rotation(sensor: Int, display: Int, front: Boolean): Int =
        if (front) (sensor + display) % 360 else (sensor - display + 360) % 360

    fun scan(mgr: CameraManager?): Scan {
        if (mgr == null) return Scan(emptyList(), 0)
        val ids = try {
            mgr.cameraIdList.toList()
        } catch (e: Exception) {
            Log.w(TAG, "Kameraliste", e)
            return Scan(emptyList(), 0)
        }
        var hidden = 0
        val cams = ids.mapNotNull { id ->
            val cam = try {
                describe(id, mgr.getCameraCharacteristics(id))
            } catch (e: Exception) {
                Log.w(TAG, "Kamera $id", e)
                null
            }
            if (cam == null) hidden++
            cam
        }
        return Scan(sorted(cams), hidden)
    }

    private fun describe(id: String, ch: CameraCharacteristics): Cam? {
        val facing = ch.get(CameraCharacteristics.LENS_FACING)
        val map = ch.get(CameraCharacteristics.SCALER_STREAM_CONFIGURATION_MAP)
        val sizes = map?.getOutputSizes(MediaCodec::class.java)
            ?: map?.getOutputSizes(SurfaceTexture::class.java) ?: emptyArray()
        val largest = sizes.maxByOrNull { it.width.toLong() * it.height }
        val ok = usable(
            facing,
            ch.get(CameraCharacteristics.REQUEST_AVAILABLE_CAPABILITIES),
            ch.get(CameraCharacteristics.SENSOR_INFO_COLOR_FILTER_ARRANGEMENT),
            largest?.width ?: 0,
            largest?.height ?: 0,
        )
        if (!ok) return null
        val sensor = ch.get(CameraCharacteristics.SENSOR_INFO_PHYSICAL_SIZE)
        val mm = equivalentMm(
            ch.get(CameraCharacteristics.LENS_INFO_AVAILABLE_FOCAL_LENGTHS)?.firstOrNull(),
            sensor?.width,
            sensor?.height,
        )
        val side = if (facing == CameraCharacteristics.LENS_FACING_FRONT) FRONT else BACK
        return Cam(id, side, mm)
    }

    /** T_CAM_LIST an den PC: {"cameras":[{"id","facing","mm"}, …]} */
    fun json(cams: List<Cam>): String {
        val arr = JSONArray()
        for (c in cams) {
            val o = JSONObject().put("id", c.id).put("facing", c.facing)
            if (c.mm != null) o.put("mm", c.mm)
            arr.put(o)
        }
        return JSONObject().put("cameras", arr).toString()
    }

    private const val TAG = "USBCD"
}
