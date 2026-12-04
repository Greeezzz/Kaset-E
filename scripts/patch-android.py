from pathlib import Path

manifest_path = Path("src-tauri/gen/android/app/src/main/AndroidManifest.xml")
if manifest_path.exists():
    s = manifest_path.read_text(encoding="utf-8")

    perms = [
        "android.permission.INTERNET",
        "android.permission.FOREGROUND_SERVICE",
        "android.permission.FOREGROUND_SERVICE_MEDIA_PLAYBACK",
        "android.permission.WAKE_LOCK",
        "android.permission.POST_NOTIFICATIONS",
        "android.permission.VIBRATE",
    ]
    for perm in perms:
        if perm not in s:
            idx = s.find(">", s.find("<manifest"))
            assert idx != -1, "<manifest> tidak ditemukan"
            s = s[: idx + 1] + f'\n    <uses-permission android:name="{perm}" />' + s[idx + 1 :]
            print(f"Menambahkan permission {perm}")

    if 'android:scheme="kaset"' not in s:
        snippet = """            <intent-filter>
                <action android:name="android.intent.action.VIEW" />
                <category android:name="android.intent.category.DEFAULT" />
                <category android:name="android.intent.category.BROWSABLE" />
                <data android:scheme="kaset" android:host="auth" android:pathPrefix="/callback" />
            </intent-filter>
        </activity>"""
        assert "</activity>" in s, "</activity> tidak ditemukan"
        s = s.replace("</activity>", snippet, 1)
        print("Menambahkan intent-filter deep link kaset://auth/callback")
    elif 'android:host="auth"' not in s or 'android:pathPrefix="/callback"' not in s:
        # Manifest lama hanya mendaftarkan skema tanpa host/path, sehingga link
        # `kaset://evil#access_token=...` juga diteruskan ke WebView.
        s = s.replace('<data android:scheme="kaset" />', '<data android:scheme="kaset" android:host="auth" android:pathPrefix="/callback" />')
        print("Mempersempit intent-filter deep link ke kaset://auth/callback")

    if "KasetPlaybackService" not in s:
        service_snippet = """        <service
            android:name=".KasetPlaybackService"
            android:exported="false"
            android:foregroundServiceType="mediaPlayback" />
    </application>"""
        assert "</application>" in s, "</application> tidak ditemukan"
        s = s.replace("</application>", service_snippet, 1)
        print("Menambahkan KasetPlaybackService ke AndroidManifest.xml")

    manifest_path.write_text(s, encoding="utf-8")

java_root = Path("src-tauri/gen/android/app/src/main/java")
main_activities = list(java_root.rglob("MainActivity.kt"))
if not main_activities:
    # `src-tauri/gen/android` hanya ada setelah `tauri android init` (butuh
    # Android SDK) dan tidak di-commit. Tanpa proyek Android tidak ada yang
    # bisa dipatch; keluar sukses supaya verifikasi desktop tidak gagal.
    print("Lewati: proyek Android belum di-generate (src-tauri/gen/android tidak ada).")
    raise SystemExit(0)
main_act = main_activities[0]
pkg_dir = main_act.parent

orig_lines = main_act.read_text(encoding="utf-8").splitlines()
pkg_line = next((line for line in orig_lines if line.startswith("package ")), "package app.kaset.desktop")

service_code = f"""{pkg_line}

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.graphics.drawable.Icon
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.media.MediaMetadata
import android.media.MediaPlayer
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import org.json.JSONObject

class KasetPlaybackService : Service() {{
  companion object {{
    const val CHANNEL_ID = "kaset_playback"
    const val NOTIF_ID = 1001
    const val ACTION_UPDATE = "app.kaset.ACTION_UPDATE"
    const val ACTION_LOAD = "app.kaset.ACTION_LOAD"
    const val ACTION_PLAY = "app.kaset.ACTION_PLAY"
    const val ACTION_PAUSE = "app.kaset.ACTION_PAUSE"
    const val ACTION_SEEK = "app.kaset.ACTION_SEEK"
    const val ACTION_VOLUME = "app.kaset.ACTION_VOLUME"
    const val ACTION_STOP = "app.kaset.ACTION_STOP"
    const val ACTION_NEXT = "app.kaset.ACTION_NEXT"
    const val ACTION_PREV = "app.kaset.ACTION_PREV"
    const val ACTION_SLEEP_TIMER = "app.kaset.ACTION_SLEEP_TIMER"

    const val EXTRA_TITLE = "title"
    const val EXTRA_START_MS = "start_ms"
    const val EXTRA_DELAY_MS = "delay_ms"
    const val EXTRA_ARTIST = "artist"
    const val EXTRA_ALBUM = "album"
    const val EXTRA_PLAYING = "playing"
    const val EXTRA_URL = "url"
    const val EXTRA_POSITION_MS = "position_ms"
    const val EXTRA_VOLUME = "volume"
  }}

  private var mediaSession: MediaSession? = null
  private var mediaPlayer: MediaPlayer? = null
  private var wakeLock: PowerManager.WakeLock? = null
  private var audioManager: AudioManager? = null
  private var focusRequest: AudioFocusRequest? = null

  private var currentTitle = "Kaset"
  private var currentArtist = ""
  private var currentAlbum = ""
  private var isPlaying = false
  private var isForeground = false
  private var isPrepared = false
  private var pendingStartMs = 0
  private var currentVolume = 1.0f

  private val sleepRunnable = Runnable {{
  handlePause()
  }}

  private val handler = Handler(Looper.getMainLooper())
  private val progressTicker = object : Runnable {{
    override fun run() {{
      val mp = mediaPlayer
      if (mp != null && isPrepared && isPlaying) {{
        try {{
          val pos = mp.currentPosition
          val dur = if (mp.duration > 0) mp.duration else 0
          emitAudioEvent("time", pos, dur, null)
        }} catch (_: Exception) {{}}
        handler.postDelayed(this, 500L)
      }}
    }}
  }}

  override fun onCreate() {{
    super.onCreate()
    createNotificationChannel()

    val session = MediaSession(this, "KasetMediaSession")
    session.setCallback(object : MediaSession.Callback() {{
      override fun onPlay() {{ handlePlay() }}
      override fun onPause() {{ handlePause() }}
      override fun onSkipToNext() {{ MainActivity.dispatchMediaAction("nexttrack") }}
      override fun onSkipToPrevious() {{ MainActivity.dispatchMediaAction("previoustrack") }}
      override fun onSeekTo(pos: Long) {{ handleSeek(pos.toInt()) }}
    }})
    session.isActive = true
    mediaSession = session

    val pm = getSystemService(Context.POWER_SERVICE) as PowerManager
    wakeLock = pm.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "Kaset::PlaybackWakeLock")
    audioManager = getSystemService(Context.AUDIO_SERVICE) as AudioManager
  }}

  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {{
    if (!isForeground) {{
      updateSessionAndNotification()
    }}

    when (intent?.action) {{
      ACTION_SLEEP_TIMER -> {{
        val delayMs = intent.getLongExtra(EXTRA_DELAY_MS, 0L)
        handler.removeCallbacks(sleepRunnable)
        if (delayMs > 0L) {{
          handler.postDelayed(sleepRunnable, delayMs)
        }}
      }}
      ACTION_LOAD -> {{
        val url = intent.getStringExtra(EXTRA_URL) ?: return START_STICKY
        val startMs = intent.getIntExtra(EXTRA_START_MS, 0)
        handleLoad(url, startMs)
      }}
      ACTION_PLAY -> handlePlay()
      ACTION_PAUSE -> handlePause()
      ACTION_SEEK -> {{
        val posMs = intent.getIntExtra(EXTRA_POSITION_MS, 0)
        handleSeek(posMs)
      }}
      ACTION_VOLUME -> {{
        val vol = intent.getFloatExtra(EXTRA_VOLUME, 1.0f)
        currentVolume = vol.coerceIn(0f, 1f)
        try {{ mediaPlayer?.setVolume(currentVolume, currentVolume) }} catch (_: Exception) {{}}
      }}
      ACTION_STOP -> handleStop()
      ACTION_NEXT -> MainActivity.dispatchMediaAction("nexttrack")
      ACTION_PREV -> MainActivity.dispatchMediaAction("previoustrack")
      ACTION_UPDATE -> {{
        intent.getStringExtra(EXTRA_TITLE)?.let {{ currentTitle = it }}
        intent.getStringExtra(EXTRA_ARTIST)?.let {{ currentArtist = it }}
        intent.getStringExtra(EXTRA_ALBUM)?.let {{ currentAlbum = it }}
        if (intent.hasExtra(EXTRA_PLAYING) && mediaPlayer == null) {{
          isPlaying = intent.getBooleanExtra(EXTRA_PLAYING, isPlaying)
        }}
        updateWakeLock()
        updateSessionAndNotification()
      }}
    }}
    return START_STICKY
  }}

  private val transitionReleaseRunnable = Runnable {{
    if (!isPlaying) {{
      updateWakeLock()
      updateSessionAndNotification()
    }}
  }}

  private fun handleLoad(url: String, startMs: Int) {{
    handler.removeCallbacks(transitionReleaseRunnable)
    // Jaga CPU tetap bangun selama proses buffer/prepare lagu berikutnya di background
    wakeLock?.let {{ wl ->
      if (!wl.isHeld) wl.acquire(60 * 60 * 1000L)
    }}
    releasePlayer()
    isPrepared = false
    isPlaying = false
    pendingStartMs = startMs.coerceAtLeast(0)
    updateSessionAndNotification()

    val mp = MediaPlayer()
    mp.setAudioAttributes(
      AudioAttributes.Builder()
        .setUsage(AudioAttributes.USAGE_MEDIA)
        .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
        .build()
    )
    mp.setWakeMode(applicationContext, PowerManager.PARTIAL_WAKE_LOCK)
    mp.setVolume(currentVolume, currentVolume)

    mp.setOnPreparedListener {{ player ->
      isPrepared = true
      if (pendingStartMs > 0) {{
        try {{ player.seekTo(pendingStartMs) }} catch (_: Exception) {{}}
      }}
      requestAudioFocus()
      player.start()
      isPlaying = true
      MainActivity.isMediaPlaying = true
      updateWakeLock()
      updateSessionAndNotification()
      emitAudioEvent("playing", player.currentPosition, player.duration.coerceAtLeast(0), null)
      startTicker()
    }}

    mp.setOnCompletionListener {{
      isPlaying = false
      stopTicker()
      // JANGAN langsung lepas WakeLock / AudioFocus di sini: JS butuh waktu
      // 1-5 detik untuk resolve_stream lagu berikutnya saat layar mati (Doze).
      // Lepas otomatis hanya jika tidak ada lagu baru dalam 15 detik.
      wakeLock?.let {{ wl ->
        if (!wl.isHeld) wl.acquire(20_000L)
      }}
      handler.removeCallbacks(transitionReleaseRunnable)
      handler.postDelayed(transitionReleaseRunnable, 15_000L)
      emitAudioEvent("ended", 0, 0, null)
    }}

    mp.setOnErrorListener {{ _, what, extra ->
      isPlaying = false
      isPrepared = false
      MainActivity.isMediaPlaying = false
      stopTicker()
      updateWakeLock()
      updateSessionAndNotification()
      emitAudioEvent("error", 0, 0, "MediaPlayer error ($what/$extra)")
      true
    }}

    try {{
      mp.setDataSource(url)
      mp.prepareAsync()
      mediaPlayer = mp
    }} catch (e: Exception) {{
      emitAudioEvent("error", 0, 0, e.message ?: "Gagal memuat stream")
      releasePlayer()
    }}
  }}

  private fun handlePlay() {{
    val mp = mediaPlayer
    if (mp != null && isPrepared) {{
      if (!mp.isPlaying) {{
        requestAudioFocus()
        mp.start()
        isPlaying = true
        MainActivity.isMediaPlaying = true
        updateWakeLock()
        updateSessionAndNotification()
        emitAudioEvent("playing", mp.currentPosition, mp.duration.coerceAtLeast(0), null)
        startTicker()
      }}
    }} else {{
      MainActivity.dispatchMediaAction("play")
    }}
  }}

  private fun handlePause() {{
    val mp = mediaPlayer
    if (mp != null && isPrepared && mp.isPlaying) {{
      mp.pause()
      isPlaying = false
      MainActivity.isMediaPlaying = false
      stopTicker()
      updateWakeLock()
      updateSessionAndNotification()
      emitAudioEvent("paused", mp.currentPosition, mp.duration.coerceAtLeast(0), null)
    }} else {{
      isPlaying = false
      MainActivity.isMediaPlaying = false
      updateWakeLock()
      updateSessionAndNotification()
      MainActivity.dispatchMediaAction("pause")
    }}
  }}

  private fun handleSeek(posMs: Int) {{
    val mp = mediaPlayer ?: return
    if (!isPrepared) return
    try {{
      // Clamp atas ke durasi dikurangi satu milidetik: seek tepat ke
      // `duration` membuat MediaPlayer menganggap lagu sudah selesai.
      val dur = mp.duration
      val batas = if (dur > 0) (dur - 1).coerceAtLeast(0) else Int.MAX_VALUE
      mp.seekTo(posMs.coerceIn(0, batas))
      emitAudioEvent("time", mp.currentPosition, mp.duration.coerceAtLeast(0), null)
      updateSessionAndNotification()
    }} catch (_: Exception) {{}}
  }}

  private fun handleStop() {{
    isPlaying = false
    MainActivity.isMediaPlaying = false
    stopTicker()
    releasePlayer()
    updateWakeLock()
    updateSessionAndNotification()
  }}

  private fun releasePlayer() {{
    mediaPlayer?.let {{
      try {{ it.stop() }} catch (_: Exception) {{}}
      try {{ it.release() }} catch (_: Exception) {{}}
    }}
    mediaPlayer = null
    isPrepared = false
  }}

  private fun startTicker() {{
    handler.removeCallbacks(progressTicker)
    handler.post(progressTicker)
  }}

  private fun stopTicker() {{
    handler.removeCallbacks(progressTicker)
  }}

  private fun emitAudioEvent(type: String, pos: Int, dur: Int, message: String?) {{
    val obj = JSONObject()
    obj.put("type", type)
    obj.put("pos", pos)
    obj.put("dur", dur)
    if (message != null) obj.put("message", message)
    MainActivity.dispatchAudioEvent(obj.toString())
  }}

  private fun updateWakeLock() {{
    val wl = wakeLock ?: return
    if (isPlaying) {{
      if (!wl.isHeld) wl.acquire(60 * 60 * 1000L)
      requestAudioFocus()
    }} else {{
      if (wl.isHeld) wl.release()
      abandonAudioFocus()
    }}
  }}

  private fun requestAudioFocus() {{
    val am = audioManager ?: return
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {{
      if (focusRequest == null) {{
        val attrs = AudioAttributes.Builder()
          .setUsage(AudioAttributes.USAGE_MEDIA)
          .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
          .build()
        focusRequest = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
          .setAudioAttributes(attrs)
          .setOnAudioFocusChangeListener {{}}
          .build()
      }}
      focusRequest?.let {{ am.requestAudioFocus(it) }}
    }} else {{
      @Suppress("DEPRECATION")
      am.requestAudioFocus(null, AudioManager.STREAM_MUSIC, AudioManager.AUDIOFOCUS_GAIN)
    }}
  }}

  private fun abandonAudioFocus() {{
    val am = audioManager ?: return
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {{
      focusRequest?.let {{ am.abandonAudioFocusRequest(it) }}
    }} else {{
      @Suppress("DEPRECATION")
      am.abandonAudioFocus(null)
    }}
  }}

  private fun updateSessionAndNotification() {{
    val session = mediaSession ?: return
    val dur = if (isPrepared) (mediaPlayer?.duration?.toLong() ?: -1L) else -1L
    val pos = if (isPrepared) (mediaPlayer?.currentPosition?.toLong() ?: PlaybackState.PLAYBACK_POSITION_UNKNOWN) else PlaybackState.PLAYBACK_POSITION_UNKNOWN

    val metadataBuilder = MediaMetadata.Builder()
      .putString(MediaMetadata.METADATA_KEY_TITLE, currentTitle)
      .putString(MediaMetadata.METADATA_KEY_ARTIST, currentArtist)
      .putString(MediaMetadata.METADATA_KEY_ALBUM, currentAlbum)
    if (dur > 0) {{
      metadataBuilder.putLong(MediaMetadata.METADATA_KEY_DURATION, dur)
    }}
    session.setMetadata(metadataBuilder.build())

    val actions = PlaybackState.ACTION_PLAY or
      PlaybackState.ACTION_PAUSE or
      PlaybackState.ACTION_PLAY_PAUSE or
      PlaybackState.ACTION_SKIP_TO_NEXT or
      PlaybackState.ACTION_SKIP_TO_PREVIOUS or
      PlaybackState.ACTION_SEEK_TO
    val state = PlaybackState.Builder()
      .setActions(actions)
      .setState(
        if (isPlaying) PlaybackState.STATE_PLAYING else PlaybackState.STATE_PAUSED,
        pos,
        if (isPlaying) 1f else 0f
      )
      .build()
    session.setPlaybackState(state)

    val notif = buildNotification(session)
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {{
      startForeground(NOTIF_ID, notif, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK)
      isForeground = true
    }} else {{
      startForeground(NOTIF_ID, notif)
      isForeground = true
    }}
  }}

  private fun buildNotification(session: MediaSession): Notification {{
    val launchIntent = packageManager.getLaunchIntentForPackage(packageName)
    val contentPi = PendingIntent.getActivity(
      this, 0, launchIntent,
      PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
    )

    val prevAction = Notification.Action.Builder(
      Icon.createWithResource(this, android.R.drawable.ic_media_previous),
      "Previous",
      servicePendingIntent(ACTION_PREV, 1)
    ).build()

    val toggleAction = Notification.Action.Builder(
      Icon.createWithResource(
        this,
        if (isPlaying) android.R.drawable.ic_media_pause else android.R.drawable.ic_media_play
      ),
      if (isPlaying) "Pause" else "Play",
      servicePendingIntent(if (isPlaying) ACTION_PAUSE else ACTION_PLAY, 2)
    ).build()

    val nextAction = Notification.Action.Builder(
      Icon.createWithResource(this, android.R.drawable.ic_media_next),
      "Next",
      servicePendingIntent(ACTION_NEXT, 3)
    ).build()

    val builder = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {{
      Notification.Builder(this, CHANNEL_ID)
    }} else {{
      @Suppress("DEPRECATION")
      Notification.Builder(this)
    }}

    return builder
      .setSmallIcon(android.R.drawable.ic_media_play)
      .setContentTitle(currentTitle)
      .setContentText(currentArtist)
      .setContentIntent(contentPi)
      .setOngoing(isPlaying)
      .setVisibility(Notification.VISIBILITY_PUBLIC)
      .addAction(prevAction)
      .addAction(toggleAction)
      .addAction(nextAction)
      .setStyle(
        Notification.MediaStyle()
          .setMediaSession(session.sessionToken)
          .setShowActionsInCompactView(0, 1, 2)
      )
      .build()
  }}

  private fun servicePendingIntent(action: String, reqCode: Int): PendingIntent {{
    val i = Intent(this, KasetPlaybackService::class.java).setAction(action)
    return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {{
      PendingIntent.getForegroundService(
        this, reqCode, i,
        PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
      )
    }} else {{
      PendingIntent.getService(
        this, reqCode, i,
        PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
      )
    }}
  }}

  private fun createNotificationChannel() {{
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {{
      val channel = NotificationChannel(
        CHANNEL_ID,
        "Kaset Playback",
        NotificationManager.IMPORTANCE_LOW
      ).apply {{
        description = "Kontrol pemutaran musik Kaset"
        setShowBadge(false)
      }}
      val nm = getSystemService(NotificationManager::class.java)
      nm.createNotificationChannel(channel)
    }}
  }}

  override fun onDestroy() {{
    stopTicker()
    releasePlayer()
    wakeLock?.let {{ if (it.isHeld) it.release() }}
    abandonAudioFocus()
    mediaSession?.isActive = false
    mediaSession?.release()
    super.onDestroy()
  }}

  override fun onBind(intent: Intent?): IBinder? = null
}}
"""

(pkg_dir / "KasetPlaybackService.kt").write_text(service_code, encoding="utf-8")
print(f"KasetPlaybackService.kt dibuat di {pkg_dir / 'KasetPlaybackService.kt'}")

kotlin_code = f"""{pkg_line}

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.webkit.JavascriptInterface
import android.webkit.WebView
import org.json.JSONObject
import androidx.activity.OnBackPressedCallback

class MainActivity : TauriActivity() {{
  companion object {{
    /** Batas panjang URL media; URL googlevideo normal jauh di bawah ini. */
    private const val MaxMediaUrlLength = 4096

    @Volatile
    private var activeWebView: WebView? = null

    @Volatile
    var isMediaPlaying: Boolean = false

    fun dispatchMediaAction(action: String) {{
      val wv = activeWebView ?: return
      val quoted = JSONObject.quote(action)
      val js = "window.dispatchEvent(new CustomEvent('kaset:media-action', {{ detail: $quoted }}));"
      wv.post {{
        wv.onResume()
        wv.resumeTimers()
        wv.evaluateJavascript(js, null)
      }}
    }}

    fun dispatchAudioEvent(jsonPayload: String) {{
      val wv = activeWebView ?: return
      // Quote dulu, parse di JS. Sebelumnya payload ditempel mentah ke source
      // JavaScript, jadi pesan error yang memuat tanda kutip bisa menyuntikkan
      // kode ke konteks WebView.
      val quoted = JSONObject.quote(jsonPayload)
      val js = "window.dispatchEvent(new CustomEvent('kaset:native-audio', {{ detail: JSON.parse($quoted) }}));"
      val needsWake = jsonPayload.contains("\\"ended\\"") || jsonPayload.contains("\\"error\\"")
      wv.post {{
        if (needsWake) {{
          wv.onResume()
          wv.resumeTimers()
        }}
        wv.evaluateJavascript(js, null)
      }}
    }}
  }}

  private var webViewRef: WebView? = null
  private var pendingOAuthUrl: String? = null

  override fun onCreate(savedInstanceState: Bundle?) {{
    super.onCreate(savedInstanceState)
    captureOAuthIntent(intent)
    requestNotificationPermissionIfNeeded()

    onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {{
      override fun handleOnBackPressed() {{
        val wv = webViewRef
        if (wv == null) {{
          moveTaskToBack(true)
          return
        }}
        wv.evaluateJavascript("(window.__kasetHandleBack ? window.__kasetHandleBack() : false)") {{ result ->
          if (result != "true") {{
            moveTaskToBack(true)
          }}
        }}
      }}
    }})
  }}

  private fun requestNotificationPermissionIfNeeded() {{
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {{
      if (checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {{
        requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), 2001)
      }}
    }}
  }}

  override fun onWebViewCreate(webView: WebView) {{
    super.onWebViewCreate(webView)
    webViewRef = webView
    activeWebView = webView
    // WebView ini hanya memuat aset aplikasi + stream audio; akses berkas dan
    // popup tidak dibutuhkan sama sekali. Tanpa ini, konten yang berhasil
    // dieksekusi bisa membaca berkas lokal lewat `file://`.
    webView.settings.apply {{
      mediaPlaybackRequiresUserGesture = false
      allowFileAccess = false
      allowContentAccess = false
      javaScriptCanOpenWindowsAutomatically = false
      setSupportMultipleWindows(false)
    }}
    webView.addJavascriptInterface(AndroidMediaBridge(), "KasetAndroidMedia")
    pendingOAuthUrl?.let {{ url ->
      deliverOAuthUrl(webView, url, 1200L)
    }}
  }}

  override fun onNewIntent(intent: Intent) {{
    super.onNewIntent(intent)
    setIntent(intent)
    captureOAuthIntent(intent)
    val url = pendingOAuthUrl ?: return
    val wv = webViewRef ?: return
    deliverOAuthUrl(wv, url, 0L)
    deliverOAuthUrl(wv, url, 500L)
  }}

  override fun onResume() {{
    super.onResume()
    webViewRef?.onResume()
    webViewRef?.resumeTimers()
    val url = pendingOAuthUrl ?: return
    val wv = webViewRef ?: return
    pendingOAuthUrl = null
    deliverOAuthUrl(wv, url, 150L)
  }}

  /**
   * Hanya terima `kaset://auth/callback`. Intent-filter di manifest sudah
   * dipersempit, tapi app lain tetap bisa memanggil activity secara eksplisit,
   * jadi validasi di sini wajib. Tanpa ini, `kaset://evil#access_token=...`
   * bisa menyuntikkan sesi Supabase milik penyerang ke WebView.
   */
  private fun isAllowedOAuthUrl(raw: String): Boolean {{
    val u = android.net.Uri.parse(raw)
    return u.scheme == "kaset" && u.host == "auth" && u.path == "/callback"
  }}

  /**
   * Jembatan JS menerima URL dari WebView. Hanya stream audio yang sah:
   * proxy lokal Kaset (loopback, http) atau CDN googlevideo (https).
   * Selain itu ditolak, supaya MediaPlayer tidak dibuat memutar `file://`
   * atau URL sembarang.
   */
  private fun isAllowedMediaUrl(raw: String): Boolean {{
    if (raw.isEmpty() || raw.length > MaxMediaUrlLength) return false
    val u = android.net.Uri.parse(raw)
    val host = u.host ?: return false
    if (host == "127.0.0.1" || host == "localhost") {{
      // Proxy audio Kaset berjalan di loopback tanpa TLS, dengan port acak
      // (tidak bisa dipatok di sini). Yang bisa dipatok: skema http dan bentuk
      // path `/stream/<id>`. Tanpa ini, WebView bisa diarahkan ke endpoint
      // loopback lain (mis. devtools, API lokal aplikasi lain) lewat jembatan
      // media.
      if (u.scheme != "http") return false
      val path = u.path ?: return false
      if (!path.startsWith("/stream/")) return false
      val id = path.substring("/stream/".length)
      if (id.isEmpty() || id.length > 64) return false
      return id.all {{ it.isLetterOrDigit() || it == '-' || it == '_' }}
    }}
    return u.scheme == "https" && host.endsWith(".googlevideo.com")
  }}

  private fun captureOAuthIntent(intent: Intent?) {{
    val raw = intent?.dataString ?: return
    if (isAllowedOAuthUrl(raw)) {{
      pendingOAuthUrl = raw
    }}
  }}

  private fun deliverOAuthUrl(webView: WebView, url: String, delayMs: Long) {{
    val quoted = JSONObject.quote(url)
    val js = "window.__KASET_PENDING_OAUTH__ = $quoted; window.dispatchEvent(new CustomEvent('kaset:oauth-url', {{ detail:$quoted }}));"
    webView.postDelayed({{
      webView.evaluateJavascript(js, null)
    }}, delayMs)
  }}

  inner class AndroidMediaBridge {{
    @JavascriptInterface
    fun updateMetadata(title: String, artist: String, album: String) {{
      val i = Intent(this@MainActivity, KasetPlaybackService::class.java).apply {{
        action = KasetPlaybackService.ACTION_UPDATE
        putExtra(KasetPlaybackService.EXTRA_TITLE, title)
        putExtra(KasetPlaybackService.EXTRA_ARTIST, artist)
        putExtra(KasetPlaybackService.EXTRA_ALBUM, album)
      }}
      startMediaService(i)
    }}

    @JavascriptInterface
    fun setSleepTimer(delayMs: Long) {{
      val i = Intent(this@MainActivity, KasetPlaybackService::class.java).apply {{
        action = KasetPlaybackService.ACTION_SLEEP_TIMER
        putExtra(KasetPlaybackService.EXTRA_DELAY_MS, delayMs)
      }}
      startMediaService(i)
    }}

    @JavascriptInterface
    fun updatePlaybackState(playing: Boolean) {{
      isMediaPlaying = playing
      val i = Intent(this@MainActivity, KasetPlaybackService::class.java).apply {{
        action = KasetPlaybackService.ACTION_UPDATE
        putExtra(KasetPlaybackService.EXTRA_PLAYING, playing)
      }}
      startMediaService(i)
    }}

    @JavascriptInterface
    fun loadUrl(url: String, startMs: Int) {{
      if (!isAllowedMediaUrl(url)) {{
        return
      }}
      val i = Intent(this@MainActivity, KasetPlaybackService::class.java).apply {{
        action = KasetPlaybackService.ACTION_LOAD
        putExtra(KasetPlaybackService.EXTRA_URL, url)
        putExtra(KasetPlaybackService.EXTRA_START_MS, startMs.coerceAtLeast(0))
      }}
      startMediaService(i)
    }}

    @JavascriptInterface
    fun play() {{
      val i = Intent(this@MainActivity, KasetPlaybackService::class.java).apply {{
        action = KasetPlaybackService.ACTION_PLAY
      }}
      startMediaService(i)
    }}

    @JavascriptInterface
    fun pause() {{
      val i = Intent(this@MainActivity, KasetPlaybackService::class.java).apply {{
        action = KasetPlaybackService.ACTION_PAUSE
      }}
      startMediaService(i)
    }}

    @JavascriptInterface
    fun seek(posMs: Int) {{
      val i = Intent(this@MainActivity, KasetPlaybackService::class.java).apply {{
        action = KasetPlaybackService.ACTION_SEEK
        putExtra(KasetPlaybackService.EXTRA_POSITION_MS, posMs.coerceAtLeast(0))
      }}
      startMediaService(i)
    }}

    @JavascriptInterface
    fun setVolume(vol: Float) {{
      val i = Intent(this@MainActivity, KasetPlaybackService::class.java).apply {{
        action = KasetPlaybackService.ACTION_VOLUME
        putExtra(KasetPlaybackService.EXTRA_VOLUME, vol)
      }}
      startMediaService(i)
    }}

    @JavascriptInterface
    fun stop() {{
      val i = Intent(this@MainActivity, KasetPlaybackService::class.java).apply {{
        action = KasetPlaybackService.ACTION_STOP
      }}
      startMediaService(i)
    }}
  }}

  private fun startMediaService(intent: Intent) {{
    try {{
      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {{
        startForegroundService(intent)
      }} else {{
        startService(intent)
      }}
    }} catch (_: Exception) {{
      // Hindari crash jika OS menolak startForegroundService saat transisi background
    }}
  }}
}}
"""

main_act.write_text(kotlin_code, encoding="utf-8")
print(f"MainActivity.kt berhasil dipatch di {main_act}")
