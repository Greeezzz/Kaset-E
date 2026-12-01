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
                <data android:scheme="kaset" />
            </intent-filter>
        </activity>"""
        assert "</activity>" in s, "</activity> tidak ditemukan"
        s = s.replace("</activity>", snippet, 1)
        print("Menambahkan intent-filter deep link kaset://")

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
assert main_activities, "MainActivity.kt tidak ditemukan"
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
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.os.Build
import android.os.IBinder
import android.os.PowerManager

class KasetPlaybackService : Service() {{
  companion object {{
    const val CHANNEL_ID = "kaset_playback"
    const val NOTIF_ID = 1001
    const val ACTION_UPDATE = "app.kaset.ACTION_UPDATE"
    const val ACTION_PLAY = "app.kaset.ACTION_PLAY"
    const val ACTION_PAUSE = "app.kaset.ACTION_PAUSE"
    const val ACTION_NEXT = "app.kaset.ACTION_NEXT"
    const val ACTION_PREV = "app.kaset.ACTION_PREV"

    const val EXTRA_TITLE = "title"
    const val EXTRA_ARTIST = "artist"
    const val EXTRA_ALBUM = "album"
    const val EXTRA_PLAYING = "playing"
  }}

  private var mediaSession: MediaSession? = null
  private var wakeLock: PowerManager.WakeLock? = null
  private var audioManager: AudioManager? = null
  private var focusRequest: AudioFocusRequest? = null
  private var currentTitle = "Kaset"
  private var currentArtist = ""
  private var currentAlbum = ""
  private var isPlaying = false

  override fun onCreate() {{
    super.onCreate()
    createNotificationChannel()

    val session = MediaSession(this, "KasetMediaSession")
    session.setCallback(object : MediaSession.Callback() {{
      override fun onPlay() {{ MainActivity.dispatchMediaAction("play") }}
      override fun onPause() {{ MainActivity.dispatchMediaAction("pause") }}
      override fun onSkipToNext() {{ MainActivity.dispatchMediaAction("nexttrack") }}
      override fun onSkipToPrevious() {{ MainActivity.dispatchMediaAction("previoustrack") }}
    }})
    session.isActive = true
    mediaSession = session

    val pm = getSystemService(Context.POWER_SERVICE) as PowerManager
    wakeLock = pm.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "Kaset::PlaybackWakeLock")
    audioManager = getSystemService(Context.AUDIO_SERVICE) as AudioManager
  }}

  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {{
    when (intent?.action) {{
      ACTION_PLAY -> MainActivity.dispatchMediaAction("play")
      ACTION_PAUSE -> MainActivity.dispatchMediaAction("pause")
      ACTION_NEXT -> MainActivity.dispatchMediaAction("nexttrack")
      ACTION_PREV -> MainActivity.dispatchMediaAction("previoustrack")
      ACTION_UPDATE -> {{
        intent.getStringExtra(EXTRA_TITLE)?.let {{ currentTitle = it }}
        intent.getStringExtra(EXTRA_ARTIST)?.let {{ currentArtist = it }}
        intent.getStringExtra(EXTRA_ALBUM)?.let {{ currentAlbum = it }}
        if (intent.hasExtra(EXTRA_PLAYING)) {{
          isPlaying = intent.getBooleanExtra(EXTRA_PLAYING, isPlaying)
        }}
        updateWakeLock()
        updateSessionAndNotification()
      }}
    }}
    return START_STICKY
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
    val metadata = MediaMetadata.Builder()
      .putString(MediaMetadata.METADATA_KEY_TITLE, currentTitle)
      .putString(MediaMetadata.METADATA_KEY_ARTIST, currentArtist)
      .putString(MediaMetadata.METADATA_KEY_ALBUM, currentAlbum)
      .build()
    session.setMetadata(metadata)

    val actions = PlaybackState.ACTION_PLAY or
      PlaybackState.ACTION_PAUSE or
      PlaybackState.ACTION_PLAY_PAUSE or
      PlaybackState.ACTION_SKIP_TO_NEXT or
      PlaybackState.ACTION_SKIP_TO_PREVIOUS
    val state = PlaybackState.Builder()
      .setActions(actions)
      .setState(
        if (isPlaying) PlaybackState.STATE_PLAYING else PlaybackState.STATE_PAUSED,
        PlaybackState.PLAYBACK_POSITION_UNKNOWN,
        if (isPlaying) 1f else 0f
      )
      .build()
    session.setPlaybackState(state)

    val notif = buildNotification(session)
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {{
      startForeground(NOTIF_ID, notif, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK)
    }} else {{
      startForeground(NOTIF_ID, notif)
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
    return PendingIntent.getService(
      this, reqCode, i,
      PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
    )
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

class MainActivity : TauriActivity() {{
  companion object {{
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
  }}

  private var webViewRef: WebView? = null
  private var pendingOAuthUrl: String? = null

  override fun onCreate(savedInstanceState: Bundle?) {{
    super.onCreate(savedInstanceState)
    captureOAuthIntent(intent)
    requestNotificationPermissionIfNeeded()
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
    webView.settings.mediaPlaybackRequiresUserGesture = false
    webView.addJavascriptInterface(AndroidMediaBridge(), "KasetAndroidMedia")
    pendingOAuthUrl?.let {{ url ->
      deliverOAuthUrl(webView, url, 1200L)
    }}
  }}

  override fun onPause() {{
    super.onPause()
    if (isMediaPlaying) {{
      webViewRef?.onResume()
      webViewRef?.resumeTimers()
    }}
  }}

  override fun onStop() {{
    super.onStop()
    if (isMediaPlaying) {{
      webViewRef?.onResume()
      webViewRef?.resumeTimers()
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

  private fun captureOAuthIntent(intent: Intent?) {{
    val raw = intent?.dataString ?: return
    if (raw.startsWith("kaset://")) {{
      pendingOAuthUrl = raw
    }}
  }}

  private fun deliverOAuthUrl(webView: WebView, url: String, delayMs: Long) {{
    val quoted = JSONObject.quote(url)
    val js = "window.__KASET_PENDING_OAUTH__ = $quoted; window.dispatchEvent(new CustomEvent('kaset:oauth-url', {{ detail: $quoted }}));"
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
    fun updatePlaybackState(playing: Boolean) {{
      isMediaPlaying = playing
      val i = Intent(this@MainActivity, KasetPlaybackService::class.java).apply {{
        action = KasetPlaybackService.ACTION_UPDATE
        putExtra(KasetPlaybackService.EXTRA_PLAYING, playing)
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
