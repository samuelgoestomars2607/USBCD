package de.samuel.usbcd

import android.content.Context
import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioTrack
import android.util.Log

/**
 * Spielt den PC-Ton über die Tablet-Lautsprecher – mit kleinem Puffer, damit
 * Ton und Bild synchron bleiben. Laufen die Takte von PC und Tablet auseinander,
 * gleicht [Drift] das unhörbar aus (0,5 % schneller oder langsamer, ohne Knacken).
 * Nur nach einem Hänger mit sehr vollem Puffer werden einzelne Häppchen verworfen.
 *
 * Alle Methoden sind synchronisiert: Der Ton-Thread schreibt, der UI-Thread gibt beim
 * Beenden frei – nie gleichzeitig.
 */
class AudioPlayer(@Suppress("unused") private val context: Context) {
    private var track: AudioTrack? = null
    private var rate = 48000
    private var channels = 2
    private var written = 0L
    private val drift = Drift()

    @Synchronized
    fun configure(sampleRate: Int, ch: Int) {
        release()
        rate = sampleRate
        channels = if (ch >= 2) 2 else 1
        val mask = if (channels == 2) AudioFormat.CHANNEL_OUT_STEREO else AudioFormat.CHANNEL_OUT_MONO
        val minBuf = AudioTrack.getMinBufferSize(rate, mask, AudioFormat.ENCODING_PCM_16BIT)
        val target = rate * channels * 2 * 40 / 1000 // ~40 ms
        val t = AudioTrack.Builder()
            .setAudioAttributes(
                AudioAttributes.Builder()
                    .setUsage(AudioAttributes.USAGE_MEDIA)
                    .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                    .build()
            )
            .setAudioFormat(
                AudioFormat.Builder()
                    .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                    .setSampleRate(rate)
                    .setChannelMask(mask)
                    .build()
            )
            .setBufferSizeInBytes(maxOf(minBuf, target))
            .setTransferMode(AudioTrack.MODE_STREAM)
            .setPerformanceMode(AudioTrack.PERFORMANCE_MODE_LOW_LATENCY)
            .build()
        t.play()
        track = t
        written = 0
        drift.reset()

        // Die Tablet-Lautstärke bleibt, wie der Nutzer sie eingestellt hat
        // (wichtig z. B. mit Kopfhörer am Tablet).
        Log.i(TAG, "Audio: $rate Hz, $channels Kanäle")
    }

    @Synchronized
    fun write(data: ByteArray, len: Int) {
        val t = track ?: return
        val frames = len / (2 * channels)
        if (frames <= 0) return
        // playbackHeadPosition läuft nach 2^32 Frames (~25 h bei 48 kHz) über – modulo rechnen,
        // sonst würde nach einem Tag Dauerbetrieb jeder Ton verworfen
        val played = t.playbackHeadPosition.toLong() and 0xFFFFFFFFL
        val queued = (written - played) and 0xFFFFFFFFL
        val queuedMs = queued * 1000 / rate
        // Notbremse (z. B. nach einem Hänger): zu viel im Puffer → dieses Stück verwerfen
        if (queuedMs > Drift.HARD_MS) return
        val out = drift.adjust(data, frames, channels, queuedMs)
        val n = if (out == null) {
            t.write(data, 0, frames * channels * 2, AudioTrack.WRITE_BLOCKING)
        } else {
            t.write(out, 0, out.size, AudioTrack.WRITE_BLOCKING)
        }
        if (n > 0) written += n / (2 * channels)
    }

    @Synchronized
    fun release() {
        track?.let {
            try {
                it.pause()
                it.flush()
                it.release()
            } catch (_: Exception) {
            }
        }
        track = null
    }

    companion object {
        private const val TAG = "USBCD"
    }
}

/**
 * Gleicht unterschiedliche Takte von PC und Tablet aus: Liegt zu viel Ton im Puffer, wird
 * jedes Stück um 0,5 % gestaucht, liegt zu wenig darin, um 0,5 % gedehnt – bis der Puffer
 * wieder im Zielbereich ist. Lineare Interpolation; Anfang und Ende jedes Stücks bleiben
 * erhalten, deshalb gibt es keine Sprünge zwischen den Stücken.
 */
class Drift {
    private var mode = 0 // -1 stauchen, 0 nichts, +1 dehnen
    private var carry = 0.0

    fun reset() {
        mode = 0
        carry = 0.0
    }

    /** PCM 16 Bit (little endian) → angepasstes PCM; null = unverändert abspielen. */
    fun adjust(data: ByteArray, frames: Int, channels: Int, queuedMs: Long): ByteArray? {
        mode = when {
            queuedMs > HIGH_START_MS -> -1
            queuedMs < LOW_START_MS -> 1
            mode == -1 && queuedMs < HIGH_STOP_MS -> 0
            mode == 1 && queuedMs > LOW_STOP_MS -> 0
            else -> mode
        }
        if (mode == 0) return null
        carry += frames * STEP
        val k = carry.toInt()
        carry -= k
        if (k == 0) return null
        return resample(data, frames, channels, frames + mode * k)
    }

    companion object {
        const val STEP = 0.005
        const val HIGH_START_MS = 80L
        const val HIGH_STOP_MS = 50L
        const val LOW_START_MS = 15L
        const val LOW_STOP_MS = 30L
        const val HARD_MS = 160L

        /** Stück mit [frames] Frames auf [outFrames] Frames umrechnen (linear). */
        fun resample(data: ByteArray, frames: Int, channels: Int, outFrames: Int): ByteArray {
            val out = ByteArray(outFrames * channels * 2)
            if (frames <= 0 || outFrames <= 0) return out
            fun sample(f: Int, c: Int): Int {
                val i = (f * channels + c) * 2
                return (data[i].toInt() and 0xFF) or (data[i + 1].toInt() shl 8)
            }
            val scale = if (outFrames > 1) (frames - 1).toDouble() / (outFrames - 1) else 0.0
            for (o in 0 until outFrames) {
                val pos = o * scale
                val a = pos.toInt().coerceAtMost(frames - 1)
                val b = (a + 1).coerceAtMost(frames - 1)
                val w = pos - a
                for (c in 0 until channels) {
                    val v = Math.round(sample(a, c) * (1 - w) + sample(b, c) * w).toInt()
                        .coerceIn(-32768, 32767)
                    val i = (o * channels + c) * 2
                    out[i] = v.toByte()
                    out[i + 1] = (v shr 8).toByte()
                }
            }
            return out
        }
    }
}
