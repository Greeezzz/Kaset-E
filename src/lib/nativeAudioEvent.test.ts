import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { parseNativeAudioDetail } from "./nativeAudioEvent";

describe("parseNativeAudioDetail", () => {
  it("menerima objek langsung dari desktop", () => {
    expect(parseNativeAudioDetail({ type: "time", pos: 10, dur: 200 })).toEqual({
      type: "time",
      pos: 10,
      dur: 200,
      message: undefined,
    });
  });

  it("mem-parse string JSON dari Android", () => {
    expect(parseNativeAudioDetail('{"type":"error","message":"gagal \\"putar\\""}')).toEqual({
      type: "error",
      pos: undefined,
      dur: undefined,
      message: 'gagal "putar"',
    });
  });

  it("menolak string yang bukan JSON", () => {
    expect(parseNativeAudioDetail("window.alert(1)")).toBeNull();
    expect(parseNativeAudioDetail('{"type":"ended"} ; alert(1)')).toBeNull();
    expect(parseNativeAudioDetail("")).toBeNull();
  });

  it("menolak payload tanpa type", () => {
    expect(parseNativeAudioDetail({})).toBeNull();
    expect(parseNativeAudioDetail({ type: 42 })).toBeNull();
    expect(parseNativeAudioDetail(null)).toBeNull();
  });
});

describe("patch Android: jembatan JS", () => {
  const skrip = readFileSync(resolve(__dirname, "../../scripts/patch-android.py"), "utf8");

  it("mematikan akses berkas dan popup di WebView", () => {
    expect(skrip).toContain("allowFileAccess = false");
    expect(skrip).toContain("allowContentAccess = false");
    expect(skrip).toContain("javaScriptCanOpenWindowsAutomatically = false");
    expect(skrip).toContain("setSupportMultipleWindows(false)");
  });

  it("memvalidasi URL media sebelum loadUrl", () => {
    expect(skrip).toContain("private fun isAllowedMediaUrl");
    expect(skrip).toContain("if (!isAllowedMediaUrl(url))");
    // Durasi dikurangi satu milidetik: seek tepat ke `duration` membuat
    // MediaPlayer menganggap lagu selesai.
    expect(skrip).toContain(
      "val batas = if (dur > 0) (dur - 1).coerceAtLeast(0) else Int.MAX_VALUE",
    );
    expect(skrip).toContain("posMs.coerceIn(0, batas)");
    // Proxy audio Kaset di Android adalah loopback http, bukan https.
    expect(skrip).toContain('if (u.scheme != "http") return false');
    // Loopback hanya boleh path stream proxy, bukan endpoint lokal lain.
    expect(skrip).toContain('path.startsWith("/stream/")');
    expect(skrip).toContain('host.endsWith(".googlevideo.com")');
    expect(skrip).not.toContain('u.scheme == "file"');
  });

  it("meng-quote payload sebelum masuk ke JavaScript", () => {
    expect(skrip).toContain("val quoted = JSONObject.quote(jsonPayload)");
    expect(skrip).toContain("detail: JSON.parse($quoted)");
  });
});
