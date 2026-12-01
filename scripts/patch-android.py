from pathlib import Path

manifest_path = Path("src-tauri/gen/android/app/src/main/AndroidManifest.xml")
if manifest_path.exists():
    s = manifest_path.read_text(encoding="utf-8")

    perms = [
        "android.permission.INTERNET",
        "android.permission.FOREGROUND_SERVICE",
        "android.permission.FOREGROUND_SERVICE_MEDIA_PLAYBACK",
        "android.permission.WAKE_LOCK",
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

    manifest_path.write_text(s, encoding="utf-8")

java_root = Path("src-tauri/gen/android/app/src/main/java")
main_activities = list(java_root.rglob("MainActivity.kt"))
assert main_activities, "MainActivity.kt tidak ditemukan"
main_act = main_activities[0]

orig_lines = main_act.read_text(encoding="utf-8").splitlines()
pkg_line = next((line for line in orig_lines if line.startswith("package ")), "package app.kaset.desktop")

kotlin_code = f"""{pkg_line}

import android.content.Intent
import android.os.Bundle
import android.webkit.WebView
import org.json.JSONObject

class MainActivity : TauriActivity() {{
  private var webViewRef: WebView? = null
  private var pendingOAuthUrl: String? = null

  override fun onCreate(savedInstanceState: Bundle?) {{
    super.onCreate(savedInstanceState)
    captureOAuthIntent(intent)
  }}

  override fun onWebViewCreate(webView: WebView) {{
    super.onWebViewCreate(webView)
    webViewRef = webView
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
    val url = pendingOAuthUrl ?: return
    val wv = webViewRef ?: return
    pendingOAuthUrl = null
    deliverOAuthUrl(wv, url, 150L)
  }}

  private fun isValidOAuthDeepLink(raw: String): Boolean {{
    if (!raw.startsWith("kaset://auth/callback")) return false
    var rest = raw.removePrefix("kaset://auth/callback")
    if (rest.startsWith("/")) rest = rest.removePrefix("/")
    if (!rest.startsWith("?") && !rest.startsWith("#")) return false
    return rest.contains("access_token=") || rest.contains("code=") || rest.contains("error=")
  }}

  private fun captureOAuthIntent(intent: Intent?) {{
    val raw = intent?.dataString ?: return
    if (isValidOAuthDeepLink(raw)) {{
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
}}
"""

main_act.write_text(kotlin_code, encoding="utf-8")
print(f"MainActivity.kt berhasil dipatch di {main_act}")