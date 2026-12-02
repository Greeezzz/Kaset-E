import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { CSSProperties } from "react";
import type { LyricsResponse, Track, TranslationResult } from "../../types";
import { audioEngine } from "../../lib/audio";
import { T } from "../../lib/strings";
import { teksBaris } from "../../lib/aksara";
import { CoverArt } from "../../components/CoverArt";
import { useCover } from "../../hooks/useCover";
import { SeekBar } from "../player/SeekBar";
import {
  IkonFullscreenExit,
  IkonNext,
  IkonPause,
  IkonPlay,
  IkonPrev,
} from "../../components/icons";
import { invoke, adaTauri } from "../../lib/tauri";

type UkuranFont = "kecil" | "sedang" | "besar";

/**
 * Tampilan Layar Penuh (Fullscreen) Lirik — Refactor Spec §4 B.
 *
 * Fitur:
 * - Ambient cover art blur 80px + opacity 0.08 di belakang grid 24x24px.
 * - Header: Info lagu ringkas (Cover kecil + Judul + Artis) di kiri atas, kontrol font/romaji/redup/close di kanan atas.
 * - Lirik: Tipografi nyaman (Sedang 28px, Besar 36px), scrollbar visual tersembunyi, kontainer max-width 820px.
 * - Footer: Control Deck lengkap (Progress Bar bersegmen + timestamp kiri/kanan + tombol Prev, Play/Pause, Next).
 * - Keyboard: Esc untuk keluar, Space untuk play/pause.
 */
export function FullscreenLyrics({
  track,
  lyricsData,
  isPlaying,
  onClose,
  onSeek,
  onToggle,
  onNext,
  onPrevious,
  positionMs = 0,
  durationMs = 0,
}: {
  track: Track | null;
  lyricsData: LyricsResponse | null;
  isPlaying: boolean;
  onClose: () => void;
  onSeek?: (ms: number) => void;
  onToggle?: () => void;
  onNext?: () => void;
  onPrevious?: () => void;
  positionMs?: number;
  durationMs?: number;
}) {
  const [ukuranFont, setUkuranFont] = useState<UkuranFont>("sedang");
  const [modeRedup, setModeRedup] = useState(false);
  const [tampilAksara, setTampilAksara] = useState(true);
  const [tampilLatin, setTampilLatin] = useState(true);
  const [tampilTerjemah, setTampilTerjemah] = useState(false);
  const [translating, setTranslating] = useState(false);
  const [translation, setTranslation] = useState<TranslationResult | null>(null);
  const [toast, setToast] = useState<{ text: string; kind: "info" | "error" } | null>(null);
  const [targetLang, setTargetLang] = useState<"id" | "en">("id");
  const [activeIndex, setActiveIndex] = useState(-1);
  const [userScrolled, setUserScrolled] = useState(false);

  const containerRef = useRef<HTMLDivElement | null>(null);
  const lineRefs = useRef<(HTMLDivElement | null)[]>([]);
  const toastTimerRef = useRef<number | null>(null);
  const userScrolledRef = useRef(userScrolled);
  userScrolledRef.current = userScrolled;

  const dataRef = useRef(lyricsData);
  dataRef.current = lyricsData;

  const coverUrl = useCover(track?.coverKey);

  // Baca setting ukuran font tersimpan
  useEffect(() => {
    if (!adaTauri()) return;
    invoke<string | null>("setting_get", { key: "lirik.ukuran_font" })
      .then((val) => {
        if (val === "kecil" || val === "sedang" || val === "besar") {
          setUkuranFont(val);
        }
      })
      .catch(() => {});
  }, []);

  const gantiUkuran = (ukuran: UkuranFont) => {
    setUkuranFont(ukuran);
    if (adaTauri()) {
      void invoke("setting_set", { key: "lirik.ukuran_font", value: ukuran }).catch(() => {});
    }
  };

  // Baca preferensi bahasa dan toggle terjemahan dari localStorage / settings
  useEffect(() => {
    const localLang = localStorage.getItem("kaset.lirik.target_lang");
    if (localLang === "en" || localLang === "id") {
      setTargetLang(localLang);
    } else if (adaTauri()) {
      void invoke<string | null>("setting_get", { key: "lirik.target_lang" }).then((val) => {
        if (val === "en" || val === "id") setTargetLang(val);
      });
    }

    const localShow = localStorage.getItem("kaset.lirik.show_translate");
    if (localShow === "1") setTampilTerjemah(true);
  }, []);

  const showFsToast = useCallback((text: string, kind: "info" | "error", durationMs = 3500) => {
    if (toastTimerRef.current) window.clearTimeout(toastTimerRef.current);
    setToast({ text, kind });
    toastTimerRef.current = window.setTimeout(() => {
      toastTimerRef.current = null;
      setToast(null);
    }, durationMs);
  }, []);

  const terjemahkanLirik = useCallback(
    async (currentData: LyricsResponse, lang: string) => {
      if (!currentData.parsed.lines.length || !track?.videoId) return;
      setTranslating(true);
      try {
        const rawLines = currentData.parsed.lines.map((l) => l.text);
        const res = await invoke<TranslationResult>("translate_lyrics", {
          trackId: track.videoId,
          targetLang: lang,
          lines: rawLines,
        });
        setTranslation(res);
        if (res.same_language) {
          showFsToast(
            T.lirikSudahBahasa(lang === "id" ? T.lirikBahasaIndonesia : T.lirikBahasaInggris),
            "info",
            3500,
          );
        }
      } catch (e) {
        console.error("Gagal terjemahkan lirik:", e);
        showFsToast(T.lirikTerjemahGagal, "error", 4000);
      } finally {
        setTranslating(false);
      }
    },
    [track?.videoId, showFsToast],
  );

  useEffect(() => {
    setTranslation(null);
    if (tampilTerjemah && lyricsData && lyricsData.parsed.lines.length > 0) {
      void terjemahkanLirik(lyricsData, targetLang);
    }
  }, [tampilTerjemah, targetLang, lyricsData, terjemahkanLirik]);

  const toggleTranslate = () => {
    setTampilTerjemah((prev) => {
      const next = !prev;
      localStorage.setItem("kaset.lirik.show_translate", next ? "1" : "0");
      return next;
    });
  };

  const pilihBahasaTerjemah = (lang: "id" | "en") => {
    setTargetLang(lang);
    localStorage.setItem("kaset.lirik.target_lang", lang);
    if (adaTauri()) {
      void invoke("setting_set", { key: "lirik.target_lang", value: lang }).catch(() => {});
    }
    if (!tampilTerjemah) {
      setTampilTerjemah(true);
      localStorage.setItem("kaset.lirik.show_translate", "1");
    }
  };

  const hasMixedScript = useMemo(() => {
    if (!lyricsData?.parsed.lines.length) return false;
    return lyricsData.parsed.lines.some((line) => {
      const b = teksBaris(line, { tampilAksara: true, tampilLatin: true });
      return b.asli !== null && b.latin !== null;
    });
  }, [lyricsData]);

  // Keyboard shortcut Esc & Space
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onClose();
      } else if (e.key === " " && e.target === document.body) {
        e.preventDefault();
        onToggle?.();
      }
    };
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [onClose, onToggle]);

  // Re-sync saat Resize / Alt-Tab (Spec §2.3)
  useEffect(() => {
    const syncScroll = () => {
      if (userScrolledRef.current || activeIndex < 0) return;
      const el = lineRefs.current[activeIndex];
      const container = containerRef.current;
      if (el && container) {
        const targetTop = el.offsetTop - container.clientHeight / 2 + el.clientHeight / 2;
        container.scrollTo({ top: Math.max(0, targetTop), behavior: "auto" });
      }
    };

    const handleVisibility = () => {
      if (!document.hidden) syncScroll();
    };

    document.addEventListener("visibilitychange", handleVisibility);
    window.addEventListener("resize", syncScroll);

    let observer: ResizeObserver | null = null;
    if (containerRef.current && typeof ResizeObserver !== "undefined") {
      observer = new ResizeObserver(() => {
        syncScroll();
      });
      observer.observe(containerRef.current);
    }

    return () => {
      document.removeEventListener("visibilitychange", handleVisibility);
      window.removeEventListener("resize", syncScroll);
      observer?.disconnect();
    };
  }, [activeIndex]);

  // Sinkronisasi posisi audio
  useEffect(() => {
    if (!isPlaying || !lyricsData?.parsed.is_synced || lyricsData.parsed.lines.length === 0) {
      return;
    }

    let rafId: number;

    const tick = () => {
      if (document.hidden) {
        rafId = requestAnimationFrame(tick);
        return;
      }

      const currentData = dataRef.current;
      if (!currentData || !currentData.parsed.is_synced) return;

      const lines = currentData.parsed.lines;
      const currentPos = audioEngine.positionMs();
      const effectivePos = currentPos + currentData.parsed.file_offset_ms + currentData.offset_ms;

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

      setActiveIndex((prev) => {
        if (targetIdx !== prev) {
          if (!userScrolledRef.current && targetIdx >= 0) {
            const el = lineRefs.current[targetIdx];
            const container = containerRef.current;
            if (el && container) {
              const targetTop = el.offsetTop - container.clientHeight / 2 + el.clientHeight / 2;
              container.scrollTo({ top: Math.max(0, targetTop), behavior: "smooth" });
            }
          }
          return targetIdx;
        }
        return prev;
      });

      rafId = requestAnimationFrame(tick);
    };

    rafId = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(rafId);
  }, [isPlaying, lyricsData]);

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

  const fontSizeMap: Record<UkuranFont, { main: number; romaji: number; gap: number }> = {
    kecil: { main: 20, romaji: 13, gap: 14 },
    sedang: { main: 28, romaji: 16, gap: 20 },
    besar: { main: 36, romaji: 19, gap: 28 },
  };

  const { main: fsMain, romaji: fsRomaji, gap: fsGap } = fontSizeMap[ukuranFont];

  return (
    <div className={`fs-layar${modeRedup ? " is-redup" : ""}`}>
      {/* Ambient cover art di belakang grid. */}
      {coverUrl && (
        <div
          aria-hidden="true"
          className="fs-ambient"
          style={{ backgroundImage: `url(${coverUrl})` }}
        />
      )}

      <div aria-hidden="true" className="fs-grid-layar" />

      {toast && (
        <div
          role="status"
          className="fs-toast"
          style={toast.kind === "info" ? { borderLeftColor: "var(--accent)" } : undefined}
        >
          {toast.text}
        </div>
      )}

      {/* Kepala: info lagu di kiri, kontrol tampilan di kanan. */}
      <header className="fs-atas">
        <div className="fs-info">
          {track && (
            <div className="fs-cover">
              <CoverArt coverKey={track.coverKey} title={track.title} size={44} radius={0} />
            </div>
          )}
          <div style={{ minWidth: 0 }}>
            <h1 className="fs-judul">{track?.title ?? T.belumAdaLagu}</h1>
            <p className="fs-artis">{track?.artist ?? "—"}</p>
          </div>
        </div>

        <div className="fs-kontrol">
          {/* Dua bentuk teks lirik: aksara asli dan latin (hanya muncul bila ada baris campuran). */}
          {hasMixedScript && (
            <>
              <button
                type="button"
                onClick={() => setTampilAksara((a) => !a)}
                aria-pressed={tampilAksara}
                className={`k-btn fs-tombol${tampilAksara ? " k-btn-accent" : ""}`}
                title={T.lirikAksaraTip}
              >
                {T.lirikAksara}
              </button>

              <button
                type="button"
                onClick={() => setTampilLatin((r) => !r)}
                aria-pressed={tampilLatin}
                className={`k-btn fs-tombol${tampilLatin ? " k-btn-accent" : ""}`}
                title={T.lirikLatinTip}
              >
                {T.lirikLatin}
              </button>
            </>
          )}

          {/* Toggle terjemahan + pemilih bahasa ID / EN */}
          <div className="lirik-translate-group" role="group" aria-label={T.lirikPilihBahasa}>
            <button
              type="button"
              onClick={toggleTranslate}
              aria-pressed={tampilTerjemah}
              className={`k-btn fs-tombol${tampilTerjemah ? " k-btn-accent" : ""}`}
              style={{ opacity: translating ? 0.7 : 1 }}
              title={T.lirikTerjemahTip(
                targetLang === "id" ? T.lirikBahasaIndonesia : T.lirikBahasaInggris,
              )}
            >
              {translating ? T.lirikMenerjemahkan : T.lirikTerjemah}
            </button>
            {(["id", "en"] as const).map((lang) => (
              <button
                key={lang}
                type="button"
                onClick={() => pilihBahasaTerjemah(lang)}
                aria-pressed={targetLang === lang}
                className={`k-btn fs-tombol lirik-lang-btn${targetLang === lang ? " k-btn-accent" : ""}`}
                title={T.lirikTerjemahTip(
                  lang === "id" ? T.lirikBahasaIndonesia : T.lirikBahasaInggris,
                )}
              >
                {lang.toUpperCase()}
              </button>
            ))}
          </div>

          {/* Ukuran huruf: satu bingkai, tiga sel. */}
          <div className="fs-ukuran" role="group" aria-label={T.fsUkuranAria}>
            {(["kecil", "sedang", "besar"] as const).map((uk) => (
              <button
                key={uk}
                type="button"
                onClick={() => gantiUkuran(uk)}
                aria-pressed={ukuranFont === uk}
                aria-label={
                  uk === "kecil"
                    ? T.fsUkuranKecil
                    : uk === "sedang"
                      ? T.fsUkuranSedang
                      : T.fsUkuranBesar
                }
                className="fs-ukuran-btn"
              >
                {uk === "kecil" ? "S" : uk === "sedang" ? "M" : "L"}
              </button>
            ))}
          </div>

          {/* Mode redup */}
          <button
            type="button"
            onClick={() => setModeRedup((m) => !m)}
            aria-pressed={modeRedup}
            className={`k-btn fs-tombol${modeRedup ? " k-btn-accent" : ""}`}
            title={T.fsModeRedupTip}
          >
            {T.modeRedup}
          </button>

          {/* Keluar layar penuh (Esc) */}
          <button
            type="button"
            onClick={onClose}
            className="k-btn fs-tombol"
            title={T.fsKeluarTip}
            aria-label={T.fsKeluarAria}
          >
            <IkonFullscreenExit size={16} />
            <span style={{ marginLeft: 4 }}>ESC</span>
          </button>
        </div>
      </header>

      {/* Area lirik: masker gradasi, lebar baca 820px. */}
      <main
        ref={containerRef}
        onWheel={() => setUserScrolled(true)}
        onTouchMove={() => setUserScrolled(true)}
        className="fs-isi"
        data-sync={lyricsData?.parsed.is_synced && activeIndex >= 0 ? "synced" : undefined}
        style={
          {
            "--fs-main": `${fsMain}px`,
            "--fs-romaji": `${fsRomaji}px`,
          } as CSSProperties
        }
      >
        {lyricsData && lyricsData.parsed.lines.length > 0 ? (
          <div className="fs-daftar" style={{ "--fs-gap": `${fsGap}px` } as CSSProperties}>
            {lyricsData.parsed.lines.map((line, idx) => {
              const aktif = lyricsData.parsed.is_synced && idx === activeIndex;
              const bentuk = teksBaris(line, { tampilAksara, tampilLatin });

              return (
                <div
                  key={idx}
                  ref={(el) => {
                    lineRefs.current[idx] = el;
                  }}
                  onClick={() => {
                    if (lyricsData.parsed.is_synced && onSeek) {
                      const targetSeek = Math.max(
                        0,
                        line.time_ms - lyricsData.parsed.file_offset_ms - lyricsData.offset_ms,
                      );
                      onSeek(targetSeek);
                      setUserScrolled(false);
                    }
                  }}
                  role={lyricsData.parsed.is_synced ? "button" : undefined}
                  tabIndex={lyricsData.parsed.is_synced ? 0 : undefined}
                  aria-current={aktif ? "true" : undefined}
                  onKeyDown={(e) => {
                    if (
                      lyricsData.parsed.is_synced &&
                      onSeek &&
                      (e.key === "Enter" || e.key === " ")
                    ) {
                      e.preventDefault();
                      onSeek(
                        Math.max(
                          0,
                          line.time_ms - lyricsData.parsed.file_offset_ms - lyricsData.offset_ms,
                        ),
                      );
                      setUserScrolled(false);
                    }
                  }}
                  className={`fs-baris${aktif ? " is-aktif" : ""}`}
                >
                  <div className={`fs-kolom${bentuk.asli === null ? " is-latin-saja" : ""}`}>
                    {bentuk.asli !== null && <span className="fs-teks">{bentuk.asli}</span>}
                    {bentuk.latin && <span className="fs-romaji">{bentuk.latin}</span>}

                    {tampilTerjemah &&
                      translation?.lines[idx] &&
                      !translation.same_language &&
                      translation.lines[idx]!.trim().toLowerCase() !==
                        line.text.trim().toLowerCase() && (
                        <span className="fs-terjemahan">{translation.lines[idx]}</span>
                      )}
                  </div>
                </div>
              );
            })}
          </div>
        ) : (
          <div className="fs-kosong">
            <p>{T.lirikTidakAda}</p>
          </div>
        )}
      </main>

      {/* Kembali ke baris aktif setelah pengguna menggulir sendiri. */}
      {userScrolled && activeIndex >= 0 && (
        <div className="fs-kembali">
          <button
            type="button"
            onClick={scrollToActive}
            className="k-btn k-btn-accent fs-tombol"
            style={{ padding: "0 18px" }}
          >
            {T.kembaliKeBarisAktif}
          </button>
        </div>
      )}

      {/* Kaki: kontrol pemutaran. */}
      <footer className="fs-bawah">
        <div className="fs-transport">
          <SeekBar
            positionMs={positionMs}
            durationMs={durationMs}
            onSeek={(ms) => onSeek?.(ms)}
            disabled={!track || !onSeek}
          />

          <div className="fs-transport-baris">
            <button
              type="button"
              onClick={onPrevious}
              disabled={!onPrevious}
              aria-label={T.laguSebelumnya}
              className="k-btn fs-tombol-nav"
            >
              <IkonPrev size={18} />
            </button>

            <button
              type="button"
              onClick={onToggle}
              disabled={!onToggle}
              aria-label={isPlaying ? T.jeda : T.putar}
              className="k-btn k-btn-accent fs-tombol-putar"
            >
              {isPlaying ? <IkonPause size={22} /> : <IkonPlay size={22} />}
            </button>

            <button
              type="button"
              onClick={onNext}
              disabled={!onNext}
              aria-label={T.laguBerikutnya}
              className="k-btn fs-tombol-nav"
            >
              <IkonNext size={18} />
            </button>
          </div>
        </div>
      </footer>
    </div>
  );
}
