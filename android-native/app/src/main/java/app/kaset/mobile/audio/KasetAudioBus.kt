package app.kaset.mobile.audio

import app.kaset.mobile.kasetcore.AndroidAudioSettings
import java.util.concurrent.atomic.AtomicReference
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/**
 * Parameter audio engine yang dibagi UI, service, dan thread audio (satu
 * proses, seperti [PlaybackStateHolder]). Tanpa lock: thread audio cukup
 * membandingkan referensi [Param] terakhir.
 *
 * Persistensi ada di `kaset-core` (FFI `audio_*`); objek ini hanya keadaan
 * yang sedang berlaku.
 */
object KasetAudioBus {
    /** Snapshot tak berubah; `gainEq` tidak pernah dimutasi setelah dibuat. */
    class Param(
        val normalisasi: Boolean,
        val gainEq: FloatArray,
        val loudnessKini: Float?,
        val loudnessBerikut: Float?,
        val adaBerikut: Boolean,
    )

    private val param = AtomicReference(
        Param(true, FloatArray(KasetDsp.BAND), null, null, false),
    )

    private val _loudnessAktif = MutableStateFlow<Float?>(null)

    /** Loudness lagu yang sedang terdengar, untuk info di sheet. */
    val loudnessAktif: StateFlow<Float?> = _loudnessAktif.asStateFlow()

    /** Toggle "Suara Mekanik Dek" (default mati). */
    @Volatile
    var deckSfx: Boolean = false

    /** Transisi lagu: `off` | `gapless` | `crossfade`. */
    @Volatile
    var modeTransisi: String = "gapless"

    /** Durasi crossfade tersimpan, detik. */
    @Volatile
    var crossfadeDtk: Int = 4

    fun baca(): Param = param.get()

    /** `gainEq` = gain efektif (nol semua bila EQ mati). */
    fun atur(normalisasi: Boolean, gainEq: FloatArray) {
        val salinan = gainEq.copyOf(KasetDsp.BAND)
        param.updateAndGet {
            Param(normalisasi, salinan, it.loudnessKini, it.loudnessBerikut, it.adaBerikut)
        }
    }

    /** Dipanggil service: loudness item aktif dan item pre-queue (bila ada). */
    fun aturTrek(kini: Float?, berikut: Float?, adaBerikut: Boolean) {
        param.updateAndGet { Param(it.normalisasi, it.gainEq, kini, berikut, adaBerikut) }
        _loudnessAktif.value = kini
    }

    /** Sample item berikutnya mulai masuk prosesor (dari thread playback). */
    fun majuTrek() {
        param.updateAndGet {
            if (it.adaBerikut) {
                Param(it.normalisasi, it.gainEq, it.loudnessBerikut, null, false)
            } else {
                it
            }
        }
    }
}

/** Terapkan preferensi dari `kaset-core` ke keadaan yang sedang berlaku. */
fun KasetAudioBus.terapkan(setelan: AndroidAudioSettings) {
    atur(setelan.normalize, setelan.effectiveBands.toFloatArray())
    deckSfx = setelan.deckSfx
    modeTransisi = setelan.transitionMode
    crossfadeDtk = setelan.crossfadeSecs.toInt()
}
