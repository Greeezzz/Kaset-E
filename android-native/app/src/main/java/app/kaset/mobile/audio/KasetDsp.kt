package app.kaset.mobile.audio

import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.exp
import kotlin.math.log10
import kotlin.math.max
import kotlin.math.pow
import kotlin.math.sin
import kotlin.math.sqrt
import kotlin.math.tanh

/**
 * Port 1:1 dari `kaset-core::audio_dsp` (v1.3.0 Batch 2): normalisasi +
 * auto-preamp, 10 biquad RBJ, soft-limiter. Pemrosesan sampel tidak boleh
 * menyeberang FFI per buffer, jadi rumusnya disalin ke sini.
 *
 * **Ubah rumus di Rust dan di sini sekaligus** (vektor uji: `vektor_paritas`).
 * File ini sengaja tanpa import Android supaya bisa diuji di JVM biasa.
 */
class KasetDsp(sampleRate: Int, channels: Int) {
    private var sampleRate = 0
    private var channels = 0
    private val targetEq = FloatArray(BAND)
    private var normalisasiDb = 0f
    private val kiniEq = FloatArray(BAND)
    private val koef = Array(BAND) { identitas() }
    private var z1 = Array(0) { DoubleArray(BAND) }
    private var z2 = Array(0) { DoubleArray(BAND) }
    private var targetGain = 1f
    private var kiniGain = 1f
    private var alfaGain = 1f
    private var alfaBlok = 1f
    private var hitungBlok = 0
    private var eqAktif = false

    init {
        aturFormat(sampleRate, channels)
    }

    /** Sesuaikan format; state filter di-reset bila berubah. */
    fun aturFormat(rate: Int, jumlahChannel: Int) {
        val sr = rate.coerceIn(8_000, 384_000)
        val ch = max(jumlahChannel, 1)
        if (sr == sampleRate && ch == channels) return
        sampleRate = sr
        channels = ch
        z1 = Array(ch) { DoubleArray(BAND) }
        z2 = Array(ch) { DoubleArray(BAND) }
        alfaGain = 1f - exp(-1f / (sr.toFloat() * TAU_RAMP))
        alfaBlok = 1f - exp(-(BLOK_RAMP.toFloat()) / (sr.toFloat() * TAU_RAMP))
        hitungKoefisien()
        hitungTargetGain()
    }

    /** `gainEq` = gain efektif (nol bila EQ mati), `normDb` = 0 bila mati. */
    fun atur(gainEq: FloatArray, normDb: Float) {
        for (i in 0 until BAND) targetEq[i] = jepitBand(gainEq[i])
        normalisasiDb = if (normDb.isFinite()) {
            normDb.coerceIn(NORMALISASI_MIN_DB, NORMALISASI_MAKS_DB)
        } else {
            0f
        }
        hitungTargetGain()
    }

    /** Lompat ke target tanpa ramp (awal stream). */
    fun langsung() {
        targetEq.copyInto(kiniEq)
        kiniGain = targetGain
        hitungKoefisien()
    }

    fun resetState() {
        for (a in z1) a.fill(0.0)
        for (a in z2) a.fill(0.0)
    }

    /** `true` bila keluaran identik dengan masukan. */
    val bypass: Boolean
        get() = !eqAktif && kiniGain == 1f && targetGain == 1f

    private fun perbaruiEqAktif() {
        var aktif = false
        for (i in 0 until BAND) {
            if (targetEq[i] != 0f || kiniEq[i] != 0f) aktif = true
        }
        eqAktif = aktif
    }

    private fun hitungTargetGain() {
        val db = normalisasiDb + preampDb(targetEq, normalisasiDb, sampleRate)
        targetGain = if (db == 0f) 1f else 10f.pow(db / 20f)
        perbaruiEqAktif()
    }

    private fun hitungKoefisien() {
        for (i in 0 until BAND) isiKoefisien(koef[i], i, kiniEq[i], sampleRate)
        perbaruiEqAktif()
    }

    /** Majukan ramp satu frame. */
    fun majuFrame() {
        if (kiniGain != targetGain) {
            kiniGain += (targetGain - kiniGain) * alfaGain
            if (abs(targetGain - kiniGain) < 1e-4f) kiniGain = targetGain
        }
        var sama = true
        for (i in 0 until BAND) {
            if (kiniEq[i] != targetEq[i]) sama = false
        }
        if (sama) {
            hitungBlok = 0
            return
        }
        if (hitungBlok == 0) {
            for (i in 0 until BAND) {
                val beda = targetEq[i] - kiniEq[i]
                if (beda == 0f) continue
                kiniEq[i] += beda * alfaBlok
                if (abs(targetEq[i] - kiniEq[i]) < 0.02f) kiniEq[i] = targetEq[i]
            }
            hitungKoefisien()
            if (!eqAktif) resetState()
        }
        hitungBlok = (hitungBlok + 1) % BLOK_RAMP
    }

    /** Proses satu sampel milik `channel`. */
    fun prosesSampel(channel: Int, masukan: Float): Float {
        if (bypass) return masukan
        val x = if (masukan.isFinite()) masukan else 0f
        var y = (x * kiniGain).toDouble()
        if (eqAktif && channel < z1.size) {
            val s1 = z1[channel]
            val s2 = z2[channel]
            for (i in 0 until BAND) {
                val k = koef[i]
                val masuk = y
                y = k.b0 * masuk + s1[i]
                s1[i] = k.b1 * masuk - k.a1 * y + s2[i]
                s2[i] = k.b2 * masuk - k.a2 * y
                // Buang denormal pada ekor hening.
                if (abs(s1[i]) < 1e-20) s1[i] = 0.0
                if (abs(s2[i]) < 1e-20) s2[i] = 0.0
            }
        }
        val out = y.toFloat()
        if (!out.isFinite()) {
            resetState()
            return 0f
        }
        return if (eqAktif || kiniGain > 1f) batasi(out) else out
    }

    /** Proses buffer interleaved di tempat (dipakai uji paritas). */
    fun proses(buf: FloatArray, dari: Int, sampai: Int) {
        var i = dari
        while (i < sampai) {
            majuFrame()
            var c = 0
            while (c < channels && i < sampai) {
                buf[i] = prosesSampel(c, buf[i])
                c++
                i++
            }
        }
    }

    /** Koefisien biquad ternormalisasi (`a0 = 1`). */
    class Koef(
        var b0: Double,
        var b1: Double,
        var b2: Double,
        var a1: Double,
        var a2: Double
    )

    companion object {
        const val BAND = 10
        const val GAIN_MAKS_DB = 12f
        const val NORMALISASI_MIN_DB = -12f
        const val NORMALISASI_MAKS_DB = 6f
        private const val Q_PEAK = 1.41
        private const val AMBANG_LIMITER = 0.89f
        private const val BLOK_RAMP = 32
        private const val TAU_RAMP = 0.015f

        val FREKUENSI = floatArrayOf(
            32f, 64f, 125f, 250f, 500f, 1000f, 2000f, 4000f, 8000f, 16000f
        )

        /** `loudnessDb` InnerTube → gain (dB). Data kosong/rusak = 0. */
        fun gainNormalisasiDb(loudnessDb: Float?): Float =
            if (loudnessDb != null && loudnessDb.isFinite()) {
                (-loudnessDb).coerceIn(NORMALISASI_MIN_DB, NORMALISASI_MAKS_DB)
            } else {
                0f
            }

        fun jepitBand(db: Float): Float =
            if (db.isFinite()) db.coerceIn(-GAIN_MAKS_DB, GAIN_MAKS_DB) else 0f

        private fun identitas() = Koef(1.0, 0.0, 0.0, 0.0, 0.0)

        /** Rumus RBJ Audio EQ Cookbook (shelf slope S = 1). */
        private fun isiKoefisien(k: Koef, indeks: Int, db: Float, sampleRate: Int) {
            if (db == 0f || FREKUENSI[indeks].toDouble() >= sampleRate * 0.45) {
                k.b0 = 1.0
                k.b1 = 0.0
                k.b2 = 0.0
                k.a1 = 0.0
                k.a2 = 0.0
                return
            }
            val a = 10.0.pow(db.toDouble() / 40.0)
            val w0 = 2.0 * PI * FREKUENSI[indeks] / sampleRate
            val sn = sin(w0)
            val cs = cos(w0)
            val b0: Double
            val b1: Double
            val b2: Double
            val a0: Double
            val a1: Double
            val a2: Double
            if (indeks == 0 || indeks == BAND - 1) {
                val alpha = sn / 2.0 * sqrt(2.0)
                val dua = 2.0 * sqrt(a) * alpha
                // `s` = +1 untuk low-shelf, -1 untuk high-shelf.
                val s = if (indeks == 0) 1.0 else -1.0
                b0 = a * ((a + 1.0) - s * (a - 1.0) * cs + dua)
                b1 = s * 2.0 * a * ((a - 1.0) - s * (a + 1.0) * cs)
                b2 = a * ((a + 1.0) - s * (a - 1.0) * cs - dua)
                a0 = (a + 1.0) + s * (a - 1.0) * cs + dua
                a1 = s * -2.0 * ((a - 1.0) + s * (a + 1.0) * cs)
                a2 = (a + 1.0) + s * (a - 1.0) * cs - dua
            } else {
                val alpha = sn / (2.0 * Q_PEAK)
                b0 = 1.0 + alpha * a
                b1 = -2.0 * cs
                b2 = 1.0 - alpha * a
                a0 = 1.0 + alpha / a
                a1 = -2.0 * cs
                a2 = 1.0 - alpha / a
            }
            k.b0 = b0 / a0
            k.b1 = b1 / a0
            k.b2 = b2 / a0
            k.a1 = a1 / a0
            k.a2 = a2 / a0
        }

        private fun magnitudoDb(k: Koef, hz: Double, sampleRate: Int): Double {
            val w = 2.0 * PI * hz / sampleRate
            val s1 = sin(w)
            val c1 = cos(w)
            val s2 = sin(2.0 * w)
            val c2 = cos(2.0 * w)
            val numRe = k.b0 + k.b1 * c1 + k.b2 * c2
            val numIm = -(k.b1 * s1 + k.b2 * s2)
            val denRe = 1.0 + k.a1 * c1 + k.a2 * c2
            val denIm = -(k.a1 * s1 + k.a2 * s2)
            val num = numRe * numRe + numIm * numIm
            val den = denRe * denRe + denIm * denIm
            return 10.0 * log10(max(num / den, 1e-12))
        }

        /** Puncak penguatan EQ (dB, >= 0) di 20 Hz - 20 kHz. */
        private fun puncakDb(gain: FloatArray, sampleRate: Int): Float {
            if (gain.all { it == 0f }) return 0f
            val kf = Array(BAND) { identitas() }
            for (i in 0 until BAND) isiKoefisien(kf[i], i, jepitBand(gain[i]), sampleRate)
            val batas = sampleRate.toFloat() * 0.49f
            var puncak = 0f
            for (n in 0 until 64 + BAND) {
                val hz = if (n < 64) 20f * 1000f.pow(n / 63f) else FREKUENSI[n - 64]
                if (hz >= batas) continue
                var total = 0.0
                for (i in 0 until BAND) total += magnitudoDb(kf[i], hz.toDouble(), sampleRate)
                puncak = max(puncak, total.toFloat())
            }
            return puncak
        }

        /** Auto-preamp (dB, <= 0), memperhitungkan redaman normalisasi. */
        fun preampDb(gain: FloatArray, normalisasiDb: Float, sampleRate: Int): Float {
            val perlu = puncakDb(gain, sampleRate) + minOf(normalisasiDb, 0f)
            return -max(perlu, 0f)
        }

        /** Soft-knee tanpa memori: linear sampai ambang, lalu menuju 1.0. */
        fun batasi(x: Float): Float {
            val a = abs(x)
            if (a <= AMBANG_LIMITER) return x
            val ruang = 1f - AMBANG_LIMITER
            val y = AMBANG_LIMITER + ruang * tanh((a - AMBANG_LIMITER) / ruang)
            return if (x < 0f) -y else y
        }
    }
}
