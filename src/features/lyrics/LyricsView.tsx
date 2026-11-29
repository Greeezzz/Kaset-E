import { useCallback, useEffect, useRef, useState } from "react";
import type {
  LrclibCandidate,
  LrclibMetadata,
  LyricsResponse,
  Track,
  TranslationResult,
} from "../../types";
import { audioEngine } from "../../lib/audio";
import { teksBaris } from "../../lib/aksara";
import { formatDuration } from "../../lib/format";
import { T } from "../../lib/strings";
import { IkonFullscreen } from "../../components/icons";
import { TombolKasetLyric } from "../../components/TombolKasetLyric";
import { invoke, runningInTauri } from "../../lib/tauri";

/**
 * LyricsView — L2/L3 `FEATURES-V3.md`.
 *
 * ## Spesifikasi L3 Tersinkron (§4 L3):
 * 1. Baris aktif disorot dengan warna kuning Endfield (latar `--accent` dengan teks `--accent-ink`,
 *    atau aksen jelas di atas latar gelap), baris lain meredup (`--ink-muted` / opacity 0.5).
 * 2. Auto-scroll halus ke baris aktif.
 * 3. Jika pengguna melakukan scroll manual (deteksi `onWheel` / `onTouchMove`), auto-scroll
 *    berhenti sementara dan muncul tombol mengambang "KEMBALI KE BARIS AKTIF".
 * 4. Klik baris lirik langsung seek ke timestamp baris tersebut via `onSeek`.
 * 5. Kontrol offset ±100 ms (dan tombol reset), tersimpan persisten ke database per lagu.
 * 6. Sinkronisasi hemat energi:
 *    - `requestAnimationFrame` hanya berjalan saat tab/jendela terlihat dan status pemutaran aktif.
 *    - Membaca posisi secara langsung via getter read-only `audioEngine.positionMs()`.
 *    - Re-render React **hanya terjadi saat indeks baris aktif benar-benar berubah**.
 * 7. Lirik non-sinkron tampil sebagai teks biasa yang bisa di-scroll.
 * 8. Impor .lrc dan drag & drop (L2) tetap terintegrasi utuh.
 */
export function LyricsView({
  track,
  onSeek,
  isPlaying = false,
  onLyricsLoaded,
  onOpenFullscreen,
}: {
  track: Track | null;
  onSeek?: (positionMs: number) => void;
  isPlaying?: boolean;
  onLyricsLoaded?: (data: LyricsResponse | null) => void;
  onOpenFullscreen?: () => void;
}) {
  const [data, setData] = useState<LyricsResponse | null>(null);
  const [loading, setLoading] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [isDragging, setIsDragging] = useState(false);

  // State sinkronisasi L3 & kontrol tampilan ala Referensi HTML
  const [activeIndex, setActiveIndex] = useState<number>(-1);
  const [userScrolled, setUserScrolled] = useState(false);
  const [offsetMs, setOffsetMs] = useState(0);
  const [tampilLatin, setTampilLatin] = useState(true);
  const [tampilAksara, setTampilAksara] = useState(true);
  const [showTranslate, setShowTranslate] = useState(false);
  const [targetLang, setTargetLang] = useState<"id" | "en">("id");
  const [translating, setTranslating] = useState(false);
  const [translation, setTranslation] = useState<TranslationResult | null>(null);
  const [toastMsg, setToastMsg] = useState<string | null>(null);
  const [syncToolsOpen, setSyncToolsOpen] = useState(false);
  const [menuOpen, setMenuOpen] = useState(false);

  // Panel pencarian manual LRCLIB (§4 L5): jalur terakhir saat judul video
  // terlalu tidak standar untuk pencarian otomatis.
  const [manualOpen, setManualOpen] = useState(false);
  const [manualQuery, setManualQuery] = useState("");
  const [manualResults, setManualResults] = useState<LrclibCandidate[]>([]);
  const [manualLoading, setManualLoading] = useState(false);
  const [manualError, setManualError] = useState<string | null>(null);

  const containerRef = useRef<HTMLDivElement | null>(null);
  const lineRefs = useRef<(HTMLDivElement | null)[]>([]);
  const fileInputRef = useRef<HTMLInputElement | null>(null);

  // Ref untuk menghindari stale closure dalam rAF loop
  const activeIndexRef = useRef(activeIndex);
  activeIndexRef.current = activeIndex;

  const userScrolledRef = useRef(userScrolled);
  userScrolledRef.current = userScrolled;

  const dataRef = useRef(data);
  dataRef.current = data;

  const offsetMsRef = useRef(offsetMs);
  offsetMsRef.current = offsetMs;

  const videoId = track?.videoId;

  // Baca preferensi bahasa dan toggle terjemahan dari localStorage / settings
  useEffect(() => {
    const localLang = localStorage.getItem("kaset.lirik.target_lang");
    if (localLang === "en" || localLang === "id") {
      setTargetLang(localLang);
    } else if (runningInTauri) {
      void invoke<string | null>("setting_get", { key: "lirik.target_lang" }).then((val) => {
        if (val === "en" || val === "id") setTargetLang(val);
      });
    }

    const localShow = localStorage.getItem("kaset.lirik.show_translate");
    if (localShow === "1") setShowTranslate(true);
  }, []);

  const terjemahkanLirik = useCallback(
    async (currentData: LyricsResponse, lang: string) => {
      if (!currentData.parsed.lines.length || !videoId) return;
      setTranslating(true);
      try {
        const rawLines = currentData.parsed.lines.map((l) => l.text);
        const res = await invoke<TranslationResult>("translate_lyrics", {
          trackId: videoId,
          targetLang: lang,
          lines: rawLines,
        });
        setTranslation(res);
        if (res.same_language) {
          setToastMsg(
            lang === "id" ? "Lirik sudah berbahasa Indonesia" : "Lyrics already in English",
          );
          setTimeout(() => setToastMsg(null), 3500);
        }
      } catch (e) {
        console.error("Gagal terjemahkan lirik:", e);
        setToastMsg("GAGAL MENERJEMAHKAN — KONEKSI TERBATAS / COBA LAGI NANTI");
        setTimeout(() => setToastMsg(null), 4000);
      } finally {
        setTranslating(false);
      }
    },
    [videoId],
  );

  useEffect(() => {
    setTranslation(null);
    if (showTranslate && data && data.parsed.lines.length > 0) {
      void terjemahkanLirik(data, targetLang);
    }
  }, [showTranslate, targetLang, data, terjemahkanLirik]);

  const toggleTranslate = () => {
    setShowTranslate((prev) => {
      const next = !prev;
      localStorage.setItem("kaset.lirik.show_translate", next ? "1" : "0");
      return next;
    });
  };

  // Muat lirik dari DB saat lagu berubah, fallback ke LRCLIB jika opt-in aktif (§4 L5)
  const muatLirik = useCallback(
    async (currentTrack: Track) => {
      setLoading(true);
      setErrorMsg(null);
      setActiveIndex(-1);
      setUserScrolled(false);
      // Panel manual selalu mulai bersih saat lagu berganti.
      setManualOpen(false);
      setManualQuery("");
      setManualResults([]);
      setManualError(null);
      try {
        let res = await invoke<LyricsResponse | null>("lyrics_get", {
          videoId: currentTrack.videoId,
        });
        if (!res && runningInTauri) {
          // Lirik belum ada di DB lokal -> Coba ambil otomatis dari LRCLIB (hanya jika lirik.lrclib diaktifkan)
          res = await invoke<LyricsResponse | null>("lyrics_fetch_lrclib", {
            videoId: currentTrack.videoId,
            title: currentTrack.title,
            artist: currentTrack.artist,
            durationSecs: currentTrack.durationMs ? currentTrack.durationMs / 1000 : null,
          });
        }
        setData(res);
        setOffsetMs(res?.offset_ms ?? 0);
        onLyricsLoaded?.(res);
      } catch (err) {
        console.warn("Gagal memuat lirik:", err);
      } finally {
        setLoading(false);
      }
    },
    [onLyricsLoaded],
  );

  useEffect(() => {
    if (!track) {
      setData(null);
      onLyricsLoaded?.(null);
      return;
    }
    void muatLirik(track);
  }, [track, muatLirik, onLyricsLoaded]);

  // Efek Sinkronisasi Hemat Energi (§4 L3):
  // Menghitung baris aktif via rAF loop hanya saat memutar & tersinkron.
  // Re-render HANYA dipicu bila index aktif berubah!
  useEffect(() => {
    if (!isPlaying || !data?.parsed.is_synced || data.parsed.lines.length === 0) {
      return;
    }

    let rafId: number;

    const tick = () => {
      // Hentikan tick jika tab sedang tidak terlihat di latar belakang
      if (document.hidden) {
        rafId = requestAnimationFrame(tick);
        return;
      }

      const currentData = dataRef.current;
      if (!currentData || !currentData.parsed.is_synced) return;

      const lines = currentData.parsed.lines;
      const currentPos = audioEngine.positionMs();
      const effectivePos = currentPos + currentData.parsed.file_offset_ms + offsetMsRef.current;

      // Cari baris terakhir dengan time_ms <= effectivePos (binary search O(log n))
      let low = 0;
      let high = lines.length - 1;
      let targetIdx = -1;

      while (low <= high) {
        const mid = Math.floor((low + high) / 2);
        if (lines[mid].time_ms <= effectivePos) {
          targetIdx = mid;
          low = mid + 1;
        } else {
          high = mid - 1;
        }
      }

      if (targetIdx !== activeIndexRef.current) {
        setActiveIndex(targetIdx);
        // Auto scroll ke baris aktif jika user tidak sedang scroll manual
        if (!userScrolledRef.current && targetIdx >= 0) {
          const el = lineRefs.current[targetIdx];
          const container = containerRef.current;
          if (el && container) {
            const targetTop = el.offsetTop - container.clientHeight / 2 + el.clientHeight / 2;
            container.scrollTo({ top: Math.max(0, targetTop), behavior: "smooth" });
          }
        }
      }

      rafId = requestAnimationFrame(tick);
    };

    rafId = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(rafId);
  }, [isPlaying, data?.parsed.is_synced, data?.parsed.lines.length]);

  // Scroll kembali ke baris aktif
  const scrollToActive = useCallback(() => {
    setUserScrolled(false);
    if (activeIndex >= 0) {
      const el = lineRefs.current[activeIndex];
      const container = containerRef.current;
      if (el && container) {
        const targetTop = el.offsetTop - container.clientHeight / 2 + el.clientHeight / 2;
        container.scrollTo({ top: Math.max(0, targetTop), behavior: "smooth" });
      }
    }
  }, [activeIndex]);

  // Klik baris lirik -> seek langsung
  const handleLineClick = useCallback(
    (timeMs: number) => {
      if (!onSeek) return;
      // Memperhitungkan file_offset dan user offset saat melompat
      const targetSeek = Math.max(0, timeMs - (data?.parsed.file_offset_ms ?? 0) - offsetMs);
      onSeek(targetSeek);
      setUserScrolled(false);
    },
    [onSeek, data?.parsed.file_offset_ms, offsetMs],
  );

  // Kontrol Offset (±100ms)
  const ubahOffset = useCallback(
    async (deltaMs: number) => {
      if (!videoId) return;
      const nextOffset = deltaMs === 0 ? 0 : offsetMs + deltaMs;
      setOffsetMs(nextOffset);
      try {
        await invoke("lyrics_set_offset", { videoId, offsetMs: nextOffset });
      } catch (err) {
        console.warn("Gagal menyimpan offset lirik:", err);
      }
    },
    [videoId, offsetMs],
  );

  // Buka panel pencarian manual dan isi kolom dengan judul yang sudah bersih.
  const bukaCariManual = useCallback(async () => {
    setSyncToolsOpen(true);
    setManualOpen(true);
    setManualError(null);
    if (manualQuery.trim() || !track) return;
    try {
      const meta = await invoke<LrclibMetadata>("lyrics_metadata_lirik", {
        title: track.title,
        artist: track.artist,
      });
      setManualQuery(meta.judul_bersih || track.title);
    } catch (err) {
      console.warn("Gagal membersihkan metadata lirik:", err);
      setManualQuery(track.title);
    }
  }, [manualQuery, track]);

  // Cari manual: user yang menentukan kata kunci, bukan sanitizer otomatis.
  const jalankanCariManual = useCallback(async () => {
    const q = manualQuery.trim();
    if (!q) return;
    setManualLoading(true);
    setManualError(null);
    try {
      const hasil = await invoke<LrclibCandidate[]>("lyrics_search_lrclib", {
        query: q,
        durationSecs: track?.durationMs ? track.durationMs / 1000 : null,
      });
      setManualResults(hasil);
      if (hasil.length === 0) setManualError(T.lrclibKosong);
    } catch (err) {
      console.warn("Gagal mencari lirik manual:", err);
      setManualResults([]);
      setManualError(T.lrclibGagal);
    } finally {
      setManualLoading(false);
    }
  }, [manualQuery, track]);

  // Terapkan kandidat pilihan user. Tersimpan per videoId, jadi pilihan yang
  // sama otomatis dipakai lagi saat video ini diputar ulang (§5 cache).
  const terapkanKandidat = useCallback(
    async (kandidat: LrclibCandidate) => {
      if (!videoId) return;
      setManualError(null);
      try {
        const res = await invoke<LyricsResponse>("lyrics_set_from_text", {
          videoId,
          text: kandidat.lrc,
          sumber: "lrclib",
          offsetMs: 0,
        });
        if (res.parsed.lines.length === 0) {
          setManualError(T.lrclibGagalSimpan);
          return;
        }
        setData(res);
        setOffsetMs(0);
        setManualOpen(false);
        setManualResults([]);
        onLyricsLoaded?.(res);
      } catch (err) {
        console.warn("Gagal menerapkan lirik pilihan:", err);
        setManualError(T.lrclibGagalSimpan);
      }
    },
    [videoId, onLyricsLoaded],
  );

  // Handler teks lirik (dari drag-drop / file picker)
  const prosesBerkas = useCallback(
    async (file: File) => {
      if (!videoId) return;
      setErrorMsg(null);

      if (file.size > 1_048_576) {
        setErrorMsg(T.lirikUkuranMaks);
        return;
      }

      try {
        const text = await file.text();
        if (!text.trim()) {
          setErrorMsg(T.lirikFormatTidakValid);
          return;
        }

        const res = await invoke<LyricsResponse>("lyrics_set_from_text", {
          videoId,
          text,
          sumber: "impor",
          offsetMs: 0,
        });

        if (res.parsed.lines.length === 0) {
          setErrorMsg(T.lirikFormatTidakValid);
          return;
        }

        setData(res);
        setOffsetMs(0);
        onLyricsLoaded?.(res);
      } catch (e) {
        console.error("Gagal membaca berkas lirik:", e);
        setErrorMsg(T.lirikGagalBaca);
      }
    },
    [videoId, onLyricsLoaded],
  );

  // Dialog Native Tauri / Browser fallback
  const handlePilihBerkas = useCallback(async () => {
    if (!videoId) return;
    setErrorMsg(null);

    if (runningInTauri) {
      try {
        const { open } = await import("@tauri-apps/plugin-dialog");
        const selected = await open({
          multiple: false,
          filters: [{ name: "Lyrics File (*.lrc, *.txt)", extensions: ["lrc", "txt"] }],
        });

        if (selected && typeof selected === "string") {
          const res = await invoke<LyricsResponse>("lyrics_import_file", {
            videoId,
            path: selected,
          });
          setData(res);
          setOffsetMs(res.offset_ms);
          onLyricsLoaded?.(res);
        }
      } catch (err) {
        const msg =
          err && typeof err === "object" && "message" in err && typeof err.message === "string"
            ? err.message
            : T.lirikGagalBaca;
        setErrorMsg(msg);
      }
    } else {
      fileInputRef.current?.click();
    }
  }, [videoId, onLyricsLoaded]);

  // Hapus lirik
  const handleHapus = useCallback(async () => {
    if (!videoId) return;
    try {
      await invoke("lyrics_delete", { videoId });
      setData(null);
      setErrorMsg(null);
      setActiveIndex(-1);
      onLyricsLoaded?.(null);
    } catch (err) {
      console.warn("Gagal menghapus lirik:", err);
    }
  }, [videoId, onLyricsLoaded]);

  // Drag & drop
  const onDragOver = (e: React.DragEvent) => {
    e.preventDefault();
    setIsDragging(true);
  };
  const onDragLeave = () => setIsDragging(false);
  const onDrop = (e: React.DragEvent) => {
    e.preventDefault();
    setIsDragging(false);
    const file = e.dataTransfer.files?.[0];
    if (file) void prosesBerkas(file);
  };

  const panelCariLirik = (
    <>
      {/* Panel CARI LIRIK (LRCLIB Search) */}
      {manualOpen && (
        <div className="lrclib-panel page-enter">
          <div className="lrclib-cari">
            <span className="lrclib-label">{T.lrclibQueryLabel.toUpperCase()}:</span>
            <input
              className="k-input lrclib-input"
              value={manualQuery}
              onChange={(e) => setManualQuery(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") {
                  e.preventDefault();
                  void jalankanCariManual();
                }
              }}
              placeholder={T.lrclibQueryHint}
              aria-label={T.lrclibQueryLabel}
            />
            <button
              type="button"
              onClick={() => void jalankanCariManual()}
              disabled={manualLoading || !manualQuery.trim()}
              className="k-btn k-btn-accent lrclib-tombol"
            >
              {manualLoading ? T.memuat : T.lrclibTombolCari}
            </button>
            <button
              type="button"
              onClick={() => {
                setManualOpen(false);
                setManualResults([]);
                setManualError(null);
              }}
              className="k-btn k-btn-quiet lrclib-tombol is-ikon"
              aria-label="Tutup pencarian lirik"
            >
              ✕
            </button>
          </div>

          {manualError && <p className="lrclib-galat">{manualError}</p>}

          {manualResults.length > 0 && (
            <div className="lrclib-tabel">
              <div className="lrclib-kepala">
                {[
                  T.lrclibHasilJudul,
                  T.lrclibHasilArtis,
                  T.lrclibHasilDurasi,
                  T.lrclibHasilStatus,
                ].map((judul) => (
                  <span key={judul}>{judul}</span>
                ))}
              </div>
              <div className="lrclib-daftar">
                {manualResults.map((kandidat) => (
                  <button
                    key={`${kandidat.id ?? "x"}-${kandidat.track_name}-${kandidat.artist_name}`}
                    type="button"
                    onClick={() => void terapkanKandidat(kandidat)}
                    className="lrclib-baris"
                    title={`${kandidat.track_name} — ${kandidat.artist_name}`}
                  >
                    <span className="lrclib-judul">{kandidat.track_name}</span>
                    <span className="lrclib-artis">{kandidat.artist_name}</span>
                    <span className="lrclib-durasi">
                      {formatDuration(kandidat.duration != null ? kandidat.duration * 1000 : null)}
                    </span>
                    <span className={`lrclib-status${kandidat.synced ? " is-sync" : ""}`}>
                      {kandidat.synced ? "SYNCED" : "PLAIN"}
                    </span>
                  </button>
                ))}
              </div>
            </div>
          )}
        </div>
      )}
    </>
  );

  return (
    <div
      onDragOver={onDragOver}
      onDragLeave={onDragLeave}
      onDrop={onDrop}
      className={`lirik-panel${isDragging ? " is-drop" : ""}${data ? "" : " is-kosong"}`}
    >
      <input
        ref={fileInputRef}
        type="file"
        accept=".lrc,.txt"
        style={{ display: "none" }}
        onChange={(e) => {
          const file = e.target.files?.[0];
          if (file) void prosesBerkas(file);
          e.target.value = "";
        }}
      />

      {toastMsg && (
        <div role="status" className="lirik-toast">
          {toastMsg}
        </div>
      )}

      {loading ? (
        <p className="lirik-memuat">{T.memuat}</p>
      ) : data ? (
        <div className="lirik-isi">
          {/* Kepala panel: judul, lencana sinkron, lalu alat. */}
          <div className="lirik-head">
            <div className="lirik-head-kiri">
              <span className="lirik-judul">02 / LYRICS</span>
              <span className={`lirik-badge${data.parsed.is_synced ? " is-sync" : ""}`}>
                {data.parsed.is_synced ? "SYNCED" : "TEXT"}
              </span>
              {offsetMs !== 0 && (
                <span className="lirik-badge is-offset">
                  {offsetMs >= 0 ? `+${offsetMs}ms` : `${offsetMs}ms`}
                </span>
              )}
            </div>

            {/* Alat: AKSARA, LATIN, TERJEMAH, SYNC TOOLS, layar penuh, menu. */}
            <div className="lirik-alat">
              {/* AKSARA di kiri LATIN: urutannya mengikuti tampilan baris
                  (aksara asli di atas, latin di bawah), jadi mata turun
                  searah dengan tombolnya. */}
              <button
                type="button"
                onClick={() => setTampilAksara((a) => !a)}
                aria-pressed={tampilAksara}
                className={`k-btn lirik-tombol${tampilAksara ? " is-aktif" : ""}`}
                title={T.lirikAksaraTip}
              >
                {T.lirikAksara}
              </button>

              <button
                type="button"
                onClick={() => setTampilLatin((r) => !r)}
                aria-pressed={tampilLatin}
                className={`k-btn lirik-tombol${tampilLatin ? " is-aktif" : ""}`}
                title={T.lirikLatinTip}
              >
                {T.lirikLatin}
              </button>

              <button
                type="button"
                onClick={toggleTranslate}
                aria-pressed={showTranslate}
                className={`k-btn lirik-tombol${showTranslate ? " is-aktif" : ""}`}
                style={{ opacity: translating ? 0.7 : 1 }}
                title={`Terjemahkan lirik ke bahasa ${targetLang === "id" ? "Indonesia" : "Inggris"}`}
              >
                {translating ? "TRANSLATING..." : "TERJEMAH"}
              </button>

              <button
                type="button"
                onClick={() => setSyncToolsOpen((o) => !o)}
                aria-expanded={syncToolsOpen}
                className={`k-btn lirik-tombol${syncToolsOpen ? " is-aktif" : ""}`}
              >
                SYNC TOOLS
              </button>

              {onOpenFullscreen && (
                <button
                  type="button"
                  onClick={onOpenFullscreen}
                  title={T.fullscreenLirik}
                  aria-label={T.fullscreenLirik}
                  className="k-btn lirik-tombol is-ikon"
                >
                  <IkonFullscreen size={14} />
                </button>
              )}

              {/* Menu tambahan */}
              <div style={{ position: "relative" }}>
                <button
                  type="button"
                  onClick={() => setMenuOpen((m) => !m)}
                  className="k-btn lirik-tombol is-ikon"
                  style={{ fontSize: 14 }}
                  aria-label="Menu opsi lirik lainnya"
                  aria-haspopup="menu"
                  aria-expanded={menuOpen}
                >
                  ⋯
                </button>
                {menuOpen && (
                  <div className="lirik-menu">
                    <button
                      type="button"
                      onClick={() => {
                        void ubahOffset(0);
                        setMenuOpen(false);
                      }}
                      className="lirik-menu-item"
                    >
                      <span>RESET OFFSET</span>
                      <span className="muted">0ms</span>
                    </button>
                    <div className="lirik-menu-sep" />
                    <button
                      type="button"
                      onClick={() => {
                        void handleHapus();
                        setMenuOpen(false);
                      }}
                      className="lirik-menu-item is-bahaya"
                    >
                      <span>HAPUS LIRIK</span>
                      <span>✕</span>
                    </button>
                  </div>
                )}
              </div>
            </div>
          </div>

          {/* Laci SYNC TOOLS */}
          {syncToolsOpen && (
            <div className="lirik-alat-baris page-enter">
              <div className="lirik-alat-grup">
                <span className="lrclib-label">OFFSET:</span>
                <button
                  type="button"
                  onClick={() => void ubahOffset(-1000)}
                  className="k-btn lirik-tombol"
                  title="Geser 1 detik (untuk MV dengan intro panjang)"
                >
                  -1s
                </button>
                <button
                  type="button"
                  onClick={() => void ubahOffset(-100)}
                  className="k-btn lirik-tombol"
                >
                  -100ms
                </button>
                <span
                  onClick={() => void ubahOffset(0)}
                  className="lirik-offset"
                  title="Klik untuk reset offset ke 0ms"
                >
                  {offsetMs >= 0 ? `+${offsetMs}ms` : `${offsetMs}ms`}
                </span>
                <button
                  type="button"
                  onClick={() => void ubahOffset(100)}
                  className="k-btn lirik-tombol"
                >
                  +100ms
                </button>
                <button
                  type="button"
                  onClick={() => void ubahOffset(1000)}
                  className="k-btn lirik-tombol"
                  title="Geser 1 detik (untuk MV dengan intro panjang)"
                >
                  +1s
                </button>
              </div>

              <div className="lirik-alat-grup">
                <TombolKasetLyric onGagal={setErrorMsg} />
                <button
                  type="button"
                  onClick={handlePilihBerkas}
                  className="k-btn k-btn-quiet lirik-tombol"
                >
                  {T.imporLrc}
                </button>
                <button
                  type="button"
                  onClick={() => void bukaCariManual()}
                  aria-expanded={manualOpen}
                  className={`k-btn lirik-tombol${manualOpen ? " is-aktif" : ""}`}
                  title="Cari lirik manual di LRCLIB"
                >
                  {T.lrclibCari}
                </button>
              </div>
            </div>
          )}

          {panelCariLirik}

          {errorMsg && <p className="lirik-galat">{errorMsg}</p>}

          {/* Area lirik dengan masker gradasi atas-bawah. */}
          <div
            ref={containerRef}
            onWheel={() => setUserScrolled(true)}
            onTouchMove={() => setUserScrolled(true)}
            className="lirik-scroll"
            data-sync={data.parsed.is_synced && activeIndex >= 0 ? "synced" : undefined}
          >
            {data.parsed.lines.map((line, idx) => {
              const aktif = data.parsed.is_synced && idx === activeIndex;
              const bentuk = teksBaris(line, { tampilAksara, tampilLatin });

              return (
                <div
                  key={idx}
                  ref={(el) => {
                    lineRefs.current[idx] = el;
                  }}
                  onClick={() => {
                    if (data.parsed.is_synced) {
                      handleLineClick(line.time_ms);
                    }
                  }}
                  role={data.parsed.is_synced ? "button" : undefined}
                  tabIndex={data.parsed.is_synced ? 0 : undefined}
                  aria-current={aktif ? "true" : undefined}
                  onKeyDown={(e) => {
                    if (data.parsed.is_synced && (e.key === "Enter" || e.key === " ")) {
                      e.preventDefault();
                      handleLineClick(line.time_ms);
                    }
                  }}
                  className={`lirik-baris${aktif ? " is-aktif" : ""}`}
                >
                  {data.parsed.is_synced && (
                    <span className="lirik-ts">{formatDuration(line.time_ms)}</span>
                  )}
                  <div className={`lirik-kolom${bentuk.asli === null ? " is-latin-saja" : ""}`}>
                    {bentuk.asli !== null && <span className="lirik-teks">{bentuk.asli}</span>}
                    {bentuk.latin && <span className="lirik-romaji">{bentuk.latin}</span>}

                    {showTranslate &&
                      translation?.lines[idx] &&
                      !translation.same_language &&
                      translation.lines[idx]!.trim().toLowerCase() !==
                        line.text.trim().toLowerCase() && (
                        <span className="lirik-terjemahan">{translation.lines[idx]}</span>
                      )}
                  </div>
                </div>
              );
            })}
          </div>

          {/* Kembali ke baris aktif setelah pengguna menggulir sendiri. */}
          {userScrolled && activeIndex >= 0 && (
            <div className="lirik-kembali">
              <button
                type="button"
                onClick={scrollToActive}
                className="k-btn k-btn-accent lirik-tombol"
                style={{ padding: "0 16px", boxShadow: "0 4px 12px rgba(0,0,0,0.3)" }}
              >
                {T.kembaliKeBarisAktif}
              </button>
            </div>
          )}
        </div>
      ) : (
        /* Keadaan kosong */
        <div className="lirik-kosong">
          <p className="lirik-kosong-teks">{T.lirikTidakAda}</p>

          {/* Satu aksi per baris, dari yang paling ringan: cari otomatis di
              LRCLIB, lalu jalur manual (unduh .lrc latin dari KasetLyric),
              lalu impor berkas sendiri. Sebelumnya ketiganya berdesakan dalam
              satu baris sehingga tidak jelas mana yang harus ditekan dulu. */}
          <button
            type="button"
            onClick={() => void bukaCariManual()}
            aria-expanded={manualOpen}
            className="k-btn lirik-tombol lirik-kosong-lebar"
          >
            {T.lrclibCari}
          </button>

          {panelCariLirik}

          {track && (
            <div className="lirik-unduh">
              <p className="lirik-unduh-teks">{T.lirikUnduhHint}</p>
              <TombolKasetLyric onGagal={setErrorMsg} />
            </div>
          )}

          <button
            type="button"
            onClick={handlePilihBerkas}
            className="k-btn k-btn-accent lirik-tombol lirik-kosong-lebar"
          >
            {T.imporLrc}
          </button>
          <p className="lirik-petunjuk">{T.lirikDropHint}</p>
          {errorMsg && <p className="lirik-galat">{errorMsg}</p>}
        </div>
      )}
    </div>
  );
}
