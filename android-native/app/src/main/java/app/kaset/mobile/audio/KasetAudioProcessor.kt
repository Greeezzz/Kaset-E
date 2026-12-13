package app.kaset.mobile.audio

import android.content.Context
import androidx.annotation.OptIn
import androidx.media3.common.C
import androidx.media3.common.audio.AudioProcessor
import androidx.media3.common.audio.BaseAudioProcessor
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.DefaultRenderersFactory
import androidx.media3.exoplayer.audio.AudioSink
import androidx.media3.exoplayer.audio.DefaultAudioSink
import androidx.media3.exoplayer.audio.ForwardingAudioSink
import java.nio.ByteBuffer
import kotlin.math.roundToInt

/**
 * Normalisasi + EQ 10-band + soft-limiter di jalur PCM ExoPlayer (16-bit dan
 * float). Volume perangkat tidak disentuh, jadi tombol volume tetap normal.
 * Saat tidak ada efek aktif, buffer disalin apa adanya.
 */
@OptIn(UnstableApi::class)
class KasetAudioProcessor : BaseAudioProcessor() {
    private var dsp: KasetDsp? = null
    private var terpakai: KasetAudioBus.Param? = null

    /** Awal stream / setelah seek: lompat ke target tanpa ramp. */
    private var segar = true

    override fun onConfigure(inputAudioFormat: AudioProcessor.AudioFormat): AudioProcessor.AudioFormat =
        when (inputAudioFormat.encoding) {
            C.ENCODING_PCM_16BIT, C.ENCODING_PCM_FLOAT -> inputAudioFormat
            // Format lain: prosesor nonaktif, lagu tetap berbunyi.
            else -> AudioProcessor.AudioFormat.NOT_SET
        }

    override fun onFlush() {
        val format = inputAudioFormat
        if (format.sampleRate <= 0 || format.channelCount <= 0) return
        val d = dsp
        if (d == null) {
            dsp = KasetDsp(format.sampleRate, format.channelCount)
        } else {
            d.aturFormat(format.sampleRate, format.channelCount)
            d.resetState()
        }
        segar = true
    }

    override fun onReset() {
        dsp = null
        terpakai = null
        segar = true
    }

    private fun sinkronkan(d: KasetDsp) {
        val p = KasetAudioBus.baca()
        if (p === terpakai && !segar) return
        terpakai = p
        d.atur(
            p.gainEq,
            if (p.normalisasi) KasetDsp.gainNormalisasiDb(p.loudnessKini) else 0f,
        )
        if (segar) {
            d.langsung()
            segar = false
        }
    }

    override fun queueInput(inputBuffer: ByteBuffer) {
        val ukuran = inputBuffer.remaining()
        if (ukuran == 0) return
        val keluar = replaceOutputBuffer(ukuran)
        val d = dsp
        if (d != null) sinkronkan(d)
        if (d != null && !d.bypass) {
            val channel = inputAudioFormat.channelCount
            var c = 0
            if (inputAudioFormat.encoding == C.ENCODING_PCM_FLOAT) {
                while (inputBuffer.remaining() >= 4) {
                    if (c == 0) d.majuFrame()
                    keluar.putFloat(d.prosesSampel(c, inputBuffer.float))
                    c = (c + 1) % channel
                }
            } else {
                while (inputBuffer.remaining() >= 2) {
                    if (c == 0) d.majuFrame()
                    val y = d.prosesSampel(c, inputBuffer.short / 32768f)
                    keluar.putShort((y * 32768f).roundToInt().coerceIn(-32768, 32767).toShort())
                    c = (c + 1) % channel
                }
            }
        }
        // Bypass (atau sisa byte tak genap): salin mentah, bit-clean.
        keluar.put(inputBuffer)
        keluar.flip()
    }
}

/**
 * RenderersFactory yang memasang [KasetAudioProcessor] dan memberi tahu kapan
 * sample lagu berikutnya (pre-queue gapless) mulai masuk, supaya gain
 * normalisasi berganti tepat di batas lagu, bukan saat sudah terdengar.
 */
@OptIn(UnstableApi::class)
class KasetRenderersFactory(context: Context) : DefaultRenderersFactory(context) {
    override fun buildAudioSink(
        context: Context,
        enableFloatOutput: Boolean,
        enableAudioTrackPlaybackParams: Boolean,
    ): AudioSink {
        val dasar = DefaultAudioSink.Builder(context)
            .setEnableFloatOutput(enableFloatOutput)
            .setEnableAudioTrackPlaybackParams(enableAudioTrackPlaybackParams)
            .setAudioProcessors(arrayOf<AudioProcessor>(KasetAudioProcessor()))
            .build()
        return object : ForwardingAudioSink(dasar) {
            private var offsetTerakhir: Long = C.TIME_UNSET

            // Offset stream renderer berubah tiap item playlist; dipanggil di
            // thread playback setelah buffer terakhir item lama dikonsumsi.
            override fun setOutputStreamOffsetUs(outputStreamOffsetUs: Long) {
                // Hanya offset yang NAIK berarti item berikutnya; offset turun
                // (mis. seek balik setelah renderer membaca item pre-queue)
                // tidak boleh memajukan gain.
                if (offsetTerakhir != C.TIME_UNSET && outputStreamOffsetUs > offsetTerakhir) {
                    KasetAudioBus.majuTrek()
                }
                offsetTerakhir = outputStreamOffsetUs
                super.setOutputStreamOffsetUs(outputStreamOffsetUs)
            }
        }
    }
}
