package app.kaset.mobile.audio

import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioTrack
import app.kaset.mobile.kasetcore.KasetCoreHandle

/**
 * Suara mekanik dek (sintesis dari `kaset-core`). Diputar sebagai
 * `USAGE_ASSISTANCE_SONIFICATION` lewat `AudioTrack` statis: tidak pernah
 * meminta audio focus, jadi musik tidak terganggu.
 */
object DeckSfx {
    const val PUTAR = "play"
    const val GANTI = "skip"
    const val BUKA = "open"
    const val TUTUP = "close"

    private const val SAMPLE_RATE = 44_100
    private val trek = HashMap<String, AudioTrack>()

    /** Sintesis sekali; panggil di thread latar. */
    fun siapkan(core: KasetCoreHandle) {
        for (kode in listOf(PUTAR, GANTI, BUKA, TUTUP)) {
            if (synchronized(trek) { trek.containsKey(kode) }) continue
            val baru = runCatching { buat(core.deckSfxPcm(kode)) }.getOrNull() ?: continue
            synchronized(trek) { trek[kode] = baru }
        }
    }

    private fun buat(pcm: ByteArray): AudioTrack? {
        if (pcm.isEmpty()) return null
        val track = AudioTrack.Builder()
            .setAudioAttributes(
                AudioAttributes.Builder()
                    .setUsage(AudioAttributes.USAGE_ASSISTANCE_SONIFICATION)
                    .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
                    .build(),
            )
            .setAudioFormat(
                AudioFormat.Builder()
                    .setSampleRate(SAMPLE_RATE)
                    .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                    .setChannelMask(AudioFormat.CHANNEL_OUT_MONO)
                    .build(),
            )
            .setTransferMode(AudioTrack.MODE_STATIC)
            .setBufferSizeInBytes(pcm.size)
            .build()
        if (track.write(pcm, 0, pcm.size) != pcm.size) {
            track.release()
            return null
        }
        return track
    }

    /** Bunyikan bila toggle menyala. Aman dipanggil dari UI. */
    fun mainkan(kode: String) {
        if (!KasetAudioBus.deckSfx) return
        val track = synchronized(trek) { trek[kode] } ?: return
        runCatching {
            track.stop()
            track.reloadStaticData()
            track.play()
        }
    }
}
