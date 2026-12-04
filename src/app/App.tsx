import { lazy, Suspense, useCallback, useEffect, useRef, useState } from "react";
import type { Route } from "./routes";
import { invoke, listen } from "../lib/tauri";
import type { LyricsResponse, PlayerState, Track } from "../types";
import { Sidebar } from "./layout/Sidebar";
import { PlayerBar } from "../features/player/PlayerBar";
import { useMenyiapkanPemutar } from "../hooks/useMenyiapkanPemutar";
import { T, subscribeAppLanguage } from "../lib/strings";

import { RightPanel } from "../features/queue/RightPanel";
import { Search } from "../features/search/Search";
import { Library } from "../features/library/Library";
import { Settings } from "../features/settings/Settings";
import { Stats } from "../features/stats/Stats";
import { usePlayerStore } from "../stores/playerStore";
import {
  useBreakpoint,
  adaSidebar,
  panelOverlay,
  panelSheet,
  adaPlayerBar,
} from "../hooks/useBreakpoint";
import { audioEngine } from "../lib/audio";
import { useQueue, type QueueView } from "../hooks/useQueue";
import { streamCache, bisaDipulihkan } from "../lib/streamCache";
import { pencatatMendengar } from "../lib/listen";
import { useLibrary } from "../hooks/useLibrary";
import { PlaylistPicker } from "../features/library/PlaylistPicker";
import { PlaylistDetailDialog } from "../features/library/PlaylistDetailDialog";
import { ImportDialog } from "../features/library/ImportDialog";
import { MixPlaylistDialog } from "../features/library/MixPlaylistDialog";
import { MobileMiniPlayer } from "../components/mobile/MobileMiniPlayer";
import { MobileBottomNav } from "../components/mobile/MobileBottomNav";
import { TacticalWalkmanSheet } from "../components/mobile/TacticalWalkmanSheet";
import { MobileTopHeader } from "../components/mobile/MobileTopHeader";
import { MobileProfileDrawer } from "../components/mobile/MobileProfileDrawer";
import { TacticalBottomSheet } from "../components/mobile/TacticalBottomSheet";
import { HomePage } from "../features/home/HomePage";
import { MediaSessionBridge } from "../lib/mediaSession";
import { recordPlaylistPlay } from "../lib/homeSignals";
import { useSyncStore } from "../stores/syncStore";
import { useUpdateStore } from "../stores/updateStore";
import { UpdateBanner } from "../components/UpdateBanner";

const KasetMode = lazy(() =>
  import("../features/player/KasetMode").then((m) => ({ default: m.KasetMode })),
);
const LyricsView = lazy(() =>
  import("../features/lyrics/LyricsView").then((m) => ({ default: m.LyricsView })),
);
const FullscreenLyrics = lazy(() =>
  import("../features/lyrics/FullscreenLyrics").then((m) => ({ default: m.FullscreenLyrics })),
);
/**
 * Kapan prefetch lagu berikutnya dipicu, dihitung dari posisi lagu aktif.
 *
 * 4 detik: cukup lama agar lagu yang baru dibuka tidak langsung memicu resolve
 * kedua (yang akan berebut slot dengan lagu aktif), cukup cepat agar prefetch
 * selesai jauh sebelum lagu berganti.
 */
const AMBANG_PREFETCH_MS = 4000;

/** Ambil pesan ramah dari error Tauri (yang datang sebagai objek {message, permanent}). */
function errMessage(err: unknown, fallback: string): string {
  if (err && typeof err === "object" && "message" in err) {
    const m = (err as { message?: unknown }).message;
    if (typeof m === "string" && m.trim()) return m.replace(/^stream:\s*/, "");
  }
  if (err instanceof Error && err.message) return err.message;
  return fallback;
}

export function App() {
  const menyiapkanPemutar = useMenyiapkanPemutar();
  const [route, setRoute] = useState<Route>("home");
  const [profileDrawerBuka, setProfileDrawerBuka] = useState(false);
  const [createSheetBuka, setCreateSheetBuka] = useState(false);
  // Mode panggung tengah: null = rute biasa (Search, Library, Stats, dll); "kaset" = KasetMode; "lyrics" = LyricsView
  const [centerMode, setCenterMode] = useState<"kaset" | "lyrics" | null>(null);
  const [fullscreenOpen, setFullscreenOpen] = useState(false);
  const [walkmanMobileBuka, setWalkmanMobileBuka] = useState(false);
  const [cachedLyrics, setCachedLyrics] = useState<LyricsResponse | null>(null);

  // Panel kanan: default TERBUKA di desktop (≥600px), tertutup di jendela sempit (<600px)
  const [queueOpen, setQueueOpen] = useState(() => {
    if (typeof window !== "undefined" && window.matchMedia) {
      return window.matchMedia("(min-width: 600px)").matches;
    }
    return true;
  });
  const [query, setQuery] = useState("");
  const [libTab, setLibTab] = useState<"Playlist" | "Favorit" | "History">("Playlist");
  // Playlist yang sedang dipilih di sidebar (null = Lagu Disukai).
  const [selectedPlaylistId, setSelectedPlaylistId] = useState<number | null>(null);
  // Sumber pemutaran aktif: ID playlist atau "favorites" (untuk tombol play/pause & equalizer).
  const [playingSourceId, setPlayingSourceId] = useState<number | "favorites" | null>(null);
  const [toast, setToast] = useState<{ message: string; kind: "error" | "ok" } | null>(null);
  const [autoplay, setAutoplay] = useState<boolean>(() => {
    try {
      return localStorage.getItem("kaset.autoplay") !== "0";
    } catch {
      return true;
    }
  });
  const radioReqIdRef = useRef(0);
  const toastTimerRef = useRef<number | null>(null);
  const preMuteVolumeRef = useRef(0.8);
  const mainRef = useRef<HTMLElement | null>(null);

  // `T` dibaca saat render, jadi mengganti bahasa harus memaksa App (akar
  // pohon komponen) render ulang. Tanpa ini, layar yang sudah tampil — mis.
  // PlayerBar dan sidebar — tetap memakai bahasa lama sampai ada state lain
  // yang berubah.
  const [, setVersiBahasa] = useState(0);
  useEffect(() => subscribeAppLanguage(() => setVersiBahasa((v) => v + 1)), []);

  const { state, setTrack, setTrackWithPosition, setPlaying, setStatus } = usePlayerStore();
  const queue = useQueue();
  const refreshQueue = queue.refresh;
  const lib = useLibrary();
  // Lagu yang sedang dipilih untuk dimasukkan ke playlist (null = dialog tutup).
  const [pickTarget, setPickTarget] = useState<Track | null>(null);
  // Dialog Nama & Detail: null = tertutup, angka = playlist yang diedit.
  // `true` di state kedua menandai playlist baru (judul dialog berbeda).
  const [detailId, setDetailId] = useState<number | null>(null);
  const [detailBaru, setDetailBaru] = useState(false);
  // Penanda bahwa dialog detail sudah disimpan. Dipakai untuk membedakan
  // "ditutup setelah simpan" dari "dibatalkan", karena keduanya memanggil
  // onClose yang sama.
  const detailTersimpanRef = useRef(false);
  // Dialog impor playlist dari berkas (Fase 5).
  const [importBuka, setImportBuka] = useState(false);
  // Dialog Mix Playlist
  const [mixBuka, setMixBuka] = useState(false);
  // Handler "lagu habis" disimpan di ref supaya effect audio tidak perlu
  // dipasang ulang setiap render (dan tidak menangkap state basi).
  const onEndedRef = useRef<() => void>(() => {});
  // Lagu yang sedang dipulihkan, supaya tidak ada dua resolve bersamaan untuk
  // lagu yang sama. Null = tidak sedang memulihkan.
  const recoveringRef = useRef<string | null>(null);
  // videoId yang benar-benar sudah dimuat ke elemen <audio>. Membedakan lagu
  // hasil pemulihan saat start (belum di-resolve) dari lagu yang sedang dijeda.
  const loadedVideoIdRef = useRef<string | null>(null);
  // Stempel waktu klik putar → event "playing" (MVP.md Fase 1.5: ukur delay).
  const playStartAtRef = useRef<{ videoId: string; at: number } | null>(null);
  // videoId yang sudah di-prefetch untuk lagu ini. Reset setiap lagu berganti,
  // supaya satu lagu hanya memicu satu prefetch (bukan tiap timeupdate).
  const prefetchRef = useRef<string | null>(null);
  // Salinan antrean terbaru untuk handler audio. Handler dipasang sekali
  // (dependency `setPlaying`), jadi membaca `queue.view` langsung dari closure
  // akan selalu mendapat nilai saat effect pertama jalan — cursor basi.
  const queueViewRef = useRef(queue.view);
  // Timer penyimpanan volume (debounce 500 ms).
  const simpanVolumeRef = useRef<number | null>(null);

  // Handler pemulihan, sama seperti onEnded: disimpan di ref supaya effect
  // audio tidak dipasang ulang setiap render.
  const onAudioErrorRef = useRef<(msg: string, code: number | null) => void>(() => {});
  // Handler kontrol dari tray / media key disimpan di ref agar listener Tauri
  // tidak dipasang ulang tiap render.
  const mediaControlsRef = useRef({
    toggle: () => {},
    next: () => {},
    previous: () => {},
  });
  // Empat tingkat lebar (DESIGN-LAYOUT §8). `isWide` dipertahankan sebagai
  // turunan supaya kode lama yang memakainya tidak perlu diubah semua — tapi
  // keputusan baru harus membaca `bp`.
  const bp = useBreakpoint();
  const isWide = adaSidebar(bp);
  const sidebarRel = bp === "rel";
  const overlayPanel = panelOverlay(bp);
  const sheetPanel = panelSheet(bp);

  const showToast = useCallback((message: string, kind: "error" | "ok", durationMs = 4000) => {
    if (toastTimerRef.current) window.clearTimeout(toastTimerRef.current);
    setToast({ message, kind });
    toastTimerRef.current = window.setTimeout(() => {
      toastTimerRef.current = null;
      setToast(null);
    }, durationMs);
  }, []);

  const notifyError = useCallback(
    (message: string) => {
      showToast(message, "error", 4000);
    },
    [showToast],
  );

  function notifyInfo(message: string, durationMs = 2800) {
    showToast(message, "ok", durationMs);
  }

  // Tangkap event toast custom (misal dari useSetting bila penyimpanan gagal)
  useEffect(() => {
    function onCustomToast(e: Event) {
      const msg = (e as CustomEvent<string>).detail;
      if (typeof msg === "string") {
        notifyError(msg);
      }
    }
    window.addEventListener("kaset:toast", onCustomToast);
    return () => window.removeEventListener("kaset:toast", onCustomToast);
  }, [notifyError]);

  // Sambungkan engine audio ke store. Engine hanya aktuator; UI tetap cerminan
  // dari apa yang benar-benar terjadi pada audio.
  useEffect(() => {
    audioEngine.setEvents({
      onTime: (positionMs, durationMs) => {
        usePlayerStore.setState((s) => ({
          state: { ...s.state, positionMs, durationMs: durationMs || s.state.durationMs },
        }));

        MediaSessionBridge.updatePositionState(positionMs, durationMs || 0);

        // Catat waktu mendengar (Fase 4a). Akumulator yang memutuskan kapan
        // menulis; di sini cuma meneruskan posisi.
        pencatatMendengar.catat(positionMs);

        // Prefetch lagu berikutnya BEBERAPA DETIK SETELAH lagu ini mulai.
        //
        // Dulu dipicu saat sisa < 15 detik. Itu terlalu telat: resolve butuh
        // ~2,5-3 detik setelah pindah ke yt-dlp onedir (dulu 5-6 detik), jadi
        // kalau lagu pendek atau pengguna skip di menit akhir, prefetch belum
        // selesai dan terdengar jeda hening.
        //
        // Sekarang dipicu sekali per lagu di detik ke-AMBANG_PREFETCH. Biaya
        // awalnya satu resolve lebih awal, dan itu ditukar dengan klik->bunyi
        // yang jauh lebih pendek untuk lagu berikutnya.
        if (!prefetchRef.current && durationMs > 0 && positionMs >= AMBANG_PREFETCH_MS) {
          const { items, cursor } = queueViewRef.current;
          const berikut = items[cursor + 1];
          if (berikut?.track.videoId) {
            prefetchRef.current = berikut.track.videoId;
            streamCache.prefetch(berikut.track.videoId);
            console.info(
              `[perf] prefetch mulai videoId=${berikut.track.videoId} pada ${Math.round(positionMs)}ms`,
            );
          }
        }
      },
      onPlaying: () => {
        if (playStartAtRef.current) {
          const { videoId, at } = playStartAtRef.current;
          playStartAtRef.current = null;
          console.info(
            `[perf] klik->playing videoId=${videoId} ms=${Math.round(performance.now() - at)}`,
          );
        }
        setPlaying(true);
        MediaSessionBridge.updatePlaybackState(true);
      },
      onPaused: () => {
        setPlaying(false);
        MediaSessionBridge.updatePlaybackState(false);
      },
      onEnded: () => {
        // Lagu selesai: lanjut otomatis ke antrean berikutnya. Kalau antrean
        // habis (repeat off), pemutaran berhenti — bukan error.
        onEndedRef.current();
      },
      onError: (msg, code) => {
        onAudioErrorRef.current(msg, code);
      },
    });
    audioEngine.setVolume(usePlayerStore.getState().state.volume);
  }, [setPlaying]);

  // Jaga ref antrean tetap segar untuk handler audio di atas.
  queueViewRef.current = queue.view;

  // Simpan posisi pemutaran berkala ke settings (debounced 1 detik)
  const simpanPosisiRef = useRef<number | null>(null);
  useEffect(() => {
    const videoId = state.track?.videoId;
    if (!videoId || state.positionMs <= 0) return;
    if (simpanPosisiRef.current) window.clearTimeout(simpanPosisiRef.current);
    simpanPosisiRef.current = window.setTimeout(() => {
      void invoke("setting_set", {
        key: `playback_pos_${videoId}`,
        value: String(Math.round(state.positionMs)),
      }).catch(() => {});
    }, 1000);
    return () => {
      if (simpanPosisiRef.current) window.clearTimeout(simpanPosisiRef.current);
    };
  }, [state.track?.videoId, state.positionMs]);

  // Pulihkan preferensi panel kanan.
  useEffect(() => {
    let hidup = true;
    void invoke<string | null>("setting_get", { key: "queue_open" })
      .then((v) => {
        if (hidup && v === "1") setQueueOpen(true);
      })
      .catch(() => {});
    return () => {
      hidup = false;
    };
  }, []);

  // Toggle panel kanan dengan persistensi
  function toggleQueue() {
    setQueueOpen((buka) => {
      const baru = !buka;
      void invoke("setting_set", { key: "queue_open", value: baru ? "1" : "0" }).catch(() => {});
      return baru;
    });
  }

  // Sinkronisasi awal: kalau antrean dipulihkan dari SQLite saat start,
  // tampilkan lagu aktif di PlayerBar (status paused) beserta posisi terakhirnya
  // supaya PlayerBar dan panel kanan selalu membaca kebenaran yang sama (DESIGN-LAYOUT §6).
  const queueCurrent = queue.view.current;
  useEffect(() => {
    if (!state.track && queueCurrent) {
      let hidup = true;
      void invoke<string | null>("setting_get", {
        key: `playback_pos_${queueCurrent.videoId}`,
      })
        .then((v) => {
          if (!hidup) return;
          const pos = v ? Number(v) : 0;
          if (Number.isFinite(pos) && pos > 0) {
            setTrackWithPosition(queueCurrent, pos);
          } else {
            setTrack(queueCurrent);
          }
        })
        .catch(() => {
          if (hidup) setTrack(queueCurrent);
        });
      return () => {
        hidup = false;
      };
    }
  }, [state.track, queueCurrent, setTrack, setTrackWithPosition]);

  // Pulihkan volume terakhir. Gagal baca bukan masalah: pakai default 0.8.
  useEffect(() => {
    let hidup = true;
    void invoke<string | null>("setting_get", { key: "volume" })
      .then((v) => {
        if (!hidup || v === null || v === undefined) return;
        const n = Number(v);
        if (!Number.isFinite(n) || n < 0 || n > 1) return;
        audioEngine.setVolume(n);
        usePlayerStore.getState().setVolume(n);
      })
      .catch(() => {});
    return () => {
      hidup = false;
    };
  }, []);

  // Sinkronkan state pemutar dari Rust. Rust yang memegang kebenaran, UI cerminan.
  useEffect(() => {
    const unsubs: (() => void)[] = [];
    let disposed = false;

    (async () => {
      const offState = await listen("player://state", (s: PlayerState) => {
        usePlayerStore.setState({ state: s });
      });
      const offQueue = await listen("queue://changed", () => {
        // Antrean dikelola hook useQueue lewat command; event ini hanya
        // memberi tahu bahwa ada perubahan dari sisi Rust. `refresh` stabil
        // (useCallback), jadi aman dipakai di dalam effect.
        void refreshQueue();
      });
      const offTrayToggle = await listen("tray://toggle-play", () =>
        mediaControlsRef.current.toggle(),
      );
      const offTrayNext = await listen("tray://next", () => mediaControlsRef.current.next());
      const offTrayPrev = await listen("tray://previous", () =>
        mediaControlsRef.current.previous(),
      );
      MediaSessionBridge.registerActionHandlers({
        play: () => {
          if (usePlayerStore.getState().state.status !== "playing") {
            mediaControlsRef.current.toggle();
          }
        },
        pause: () => {
          if (usePlayerStore.getState().state.status === "playing") {
            mediaControlsRef.current.toggle();
          }
        },
        nexttrack: () => mediaControlsRef.current.next(),
        previoustrack: () => mediaControlsRef.current.previous(),
      });
      if (disposed) {
        offState();
        offQueue();
        offTrayToggle();
        offTrayNext();
        offTrayPrev();
      } else {
        unsubs.push(offState, offQueue, offTrayToggle, offTrayNext, offTrayPrev);
      }
    })();

    return () => {
      disposed = true;
      unsubs.forEach((u) => u());
    };
  }, [refreshQueue]);

  // Handler Hardware Back Button Android & navigasi riwayat:
  // Tutup dialog modal/bottom sheet -> Tutup Walkman Mobile -> Kembali ke tab sebelumnya -> Keluar.
  useEffect(() => {
    function onPopState(e: PopStateEvent) {
      if (walkmanMobileBuka) {
        e.preventDefault();
        setWalkmanMobileBuka(false);
        return;
      }
      if (fullscreenOpen) {
        e.preventDefault();
        setFullscreenOpen(false);
        return;
      }
      if (importBuka) {
        e.preventDefault();
        setImportBuka(false);
        return;
      }
      if (mixBuka) {
        e.preventDefault();
        setMixBuka(false);
        return;
      }
      if (pickTarget) {
        e.preventDefault();
        setPickTarget(null);
        return;
      }
      if (detailId !== null) {
        e.preventDefault();
        setDetailId(null);
        return;
      }
    }

    window.addEventListener("popstate", onPopState);
    return () => window.removeEventListener("popstate", onPopState);
  }, [walkmanMobileBuka, fullscreenOpen, importBuka, mixBuka, pickTarget, detailId]);
  const keyHandlersRef = useRef<{
    toggleQueue: () => void;
    togglePlay: () => void;
    seekDelta: (deltaMs: number) => void;
    toggleMute: () => void;
    focusSearch: () => void;
    handleEscape: () => void;
  }>({
    toggleQueue: () => {},
    togglePlay: () => {},
    seekDelta: () => {},
    toggleMute: () => {},
    focusSearch: () => {},
    handleEscape: () => {},
  });

  keyHandlersRef.current = {
    toggleQueue,
    togglePlay,
    seekDelta: (deltaMs: number) => {
      const s = usePlayerStore.getState().state;
      if (!s.track) return;
      const maxMs = s.durationMs > 0 ? s.durationMs : s.positionMs + Math.max(0, deltaMs);
      const nextMs = Math.max(0, Math.min(maxMs, s.positionMs + deltaMs));
      handleSeek(nextMs);
    },
    toggleMute: () => {
      const vol = usePlayerStore.getState().state.volume;
      if (vol > 0) {
        preMuteVolumeRef.current = vol;
        handleVolume(0);
      } else {
        handleVolume(preMuteVolumeRef.current > 0 ? preMuteVolumeRef.current : 0.8);
      }
    },
    focusSearch: () => {
      setCenterMode(null);
      setRoute("search");
      window.requestAnimationFrame(() => {
        document.querySelector<HTMLInputElement>('input[type="search"]')?.focus();
      });
    },
    handleEscape: () => {
      if (fullscreenOpen) {
        setFullscreenOpen(false);
      } else if (centerMode) {
        setCenterMode(null);
      }
    },
  };

  useEffect(() => {
    if (!isWide) return;
    function isEditableTarget(target: EventTarget | null): boolean {
      const el = target as HTMLElement | null;
      if (!el) return false;
      const tag = el.tagName;
      return tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || el.isContentEditable;
    }
    function isInteractiveControl(target: EventTarget | null): boolean {
      const el = target as HTMLElement | null;
      if (!el) return false;
      return Boolean(el.closest('button, a, [role="button"], [role="slider"], [role="menuitem"]'));
    }
    function onKey(e: KeyboardEvent) {
      if (e.ctrlKey || e.metaKey) {
        if (e.key.toLowerCase() === "q") {
          e.preventDefault();
          keyHandlersRef.current.toggleQueue();
        } else if (e.key.toLowerCase() === "k") {
          e.preventDefault();
          keyHandlersRef.current.focusSearch();
        }
        return;
      }
      if (e.altKey || isEditableTarget(e.target)) return;
      if (e.key === " " && !isInteractiveControl(e.target)) {
        e.preventDefault();
        keyHandlersRef.current.togglePlay();
      } else if (e.key === "ArrowLeft" && !isInteractiveControl(e.target)) {
        e.preventDefault();
        keyHandlersRef.current.seekDelta(-5000);
      } else if (e.key === "ArrowRight" && !isInteractiveControl(e.target)) {
        e.preventDefault();
        keyHandlersRef.current.seekDelta(5000);
      } else if (e.key.toLowerCase() === "m") {
        e.preventDefault();
        keyHandlersRef.current.toggleMute();
      } else if (e.key === "Escape") {
        keyHandlersRef.current.handleEscape();
      }
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [isWide]);

  /** Putar lagu. Kalau belum ada di antrean, masukkan dulu supaya
   *  next/prev punya konteks — inilah yang membuat "putar dari pencarian"
   *  terasa seperti player sungguhan, bukan satu lagu lepas. */
  /** Jalankan audio untuk satu lagu. Tidak menyentuh antrean sama sekali. */
  async function startAudio(t: Track, startAtMs = 0) {
    playStartAtRef.current = { videoId: t.videoId, at: performance.now() };
    // Lagu berganti: prefetch berikutnya boleh dijadwalkan lagi.
    prefetchRef.current = null;
    // Sisa waktu lagu sebelumnya dikirim dulu supaya tidak hilang saat skip.
    pencatatMendengar.gantiLagu(t.videoId);
    if (startAtMs > 0) {
      setTrackWithPosition(t, startAtMs);
    } else {
      setTrack(t);
    }
    MediaSessionBridge.updateMetadata(t);
    setStatus("loading");
    // Riwayat dicatat di sini karena inilah titik lagu benar-benar diminta
    // diputar — bukan saat diklik dan resolve-nya gagal.
    void lib.recordPlay(t);
    try {
      // URL diambil dari cache kalau masih layak. Resolve memanggil yt-dlp dan
      // memakan beberapa detik — memutarnya ulang untuk lagu yang sama persis
      // adalah pemborosan yang terasa oleh user.
      const stream = await streamCache.get(t.videoId);
      await audioEngine.load(stream.url, startAtMs, stream.mime);
      loadedVideoIdRef.current = t.videoId;
    } catch (err) {
      console.error("putar gagal:", err);
      loadedVideoIdRef.current = null;
      setStatus("error");
      notifyError(errMessage(err, T.errGagalPutarLagu));
    }
  }

  /** Pulihkan satu lagu dengan URL baru, lanjut dari posisi terakhir.
   *
   *  Dipanggil hanya saat audio gagal dengan kode yang bisa disembuhkan
   *  (jaringan / sumber ditolak). Sengaja tidak rekursif: satu kali percobaan
   *  per lagu, supaya URL yang terus ditolak tidak menjadi loop resolve tanpa
   *  akhir yang menghabiskan kuota dan mengunci circuit breaker. */
  async function recoverStream(t: Track, resumeAtMs: number) {
    if (recoveringRef.current === t.videoId) return;
    recoveringRef.current = t.videoId;
    setStatus("loading");
    try {
      streamCache.invalidate(t.videoId);
      const stream = await streamCache.get(t.videoId, true);
      await audioEngine.load(stream.url, resumeAtMs, stream.mime);
      loadedVideoIdRef.current = t.videoId;
      setPlaying(true);
    } catch (err) {
      // Percobaan kedua juga gagal: berhenti dengan jujur, jangan berpura-pura.
      console.error("pemulihan stream gagal:", err);
      loadedVideoIdRef.current = null;
      setStatus("error");
      notifyError(errMessage(err, T.errStreamTidakPulih));
    } finally {
      recoveringRef.current = null;
    }
  }

  /** Putar lagu yang diklik user. Kalau belum ada di antrean, masukkan dulu
   *  supaya next/prev punya konteks — inilah yang membuat "putar dari
   *  pencarian" terasa seperti player sungguhan, bukan satu lagu lepas. */
  async function handlePlay(t: Track) {
    // Sinkron di dalam gesture tap — lihat catatan di `togglePlay`.
    audioEngine.unlock();
    // Cari posisi di antrean berdasarkan indeks, bukan judul: lagu yang sama
    // boleh muncul dua kali, dan `findIndex` akan selalu menemukan yang
    // pertama — itu membuat cursor melompat ke lagu yang salah.
    const existing = queue.view.items.findIndex(
      (i, pos) => i.track.videoId === t.videoId && pos > queue.view.cursor,
    );
    const fallback = queue.view.items.findIndex((i) => i.track.videoId === t.videoId);
    const pos = existing >= 0 ? existing : fallback;

    if (pos >= 0) {
      if (pos !== queue.view.cursor) await queue.jump(pos);
    } else {
      // Lagu belum ada di antrean: tambahkan SEKALIGUS jadikan aktif.
      // `queue.add` saja tidak memindahkan cursor, jadi panel antrean akan
      // tetap menampilkan lagu lama sebagai "sedang diputar" sementara audio
      // sudah memutar lagu baru.
      await queue.playNow(t);
    }
    setPlayingSourceId(null);
    await startAudio(t);
  }

  /** Putar lagu pada posisi tertentu di antrean, lalu sinkronkan player. */
  async function playQueueIndex(position: number) {
    const v = await queue.jump(position);
    if (v?.current) {
      await startAudio(v.current);
    }
  }

  /** Kembali ke lagu sebelumnya di antrean. */
  async function playPreviousInQueue() {
    const v = await queue.previous();
    if (!v?.current) return;
    await startAudio(v.current);
  }

  /** Lanjut ke lagu berikutnya di antrean. `null` = antrean habis. */
  async function playNextInQueue() {
    const v = await queue.next();
    if (!v?.current) {
      setPlaying(false);
      return;
    }
    await startAudio(v.current);
  }

  /** Dipanggil saat audio benar-benar habis. */
  async function handleEnded() {
    // Repeat one: ulang lagu yang sama tanpa menyentuh antrean.
    if (queue.view.repeat === "one" && queue.view.current) {
      // Ulang lagu yang sama: cursor tidak berubah, audio dimuat ulang.
      await startAudio(queue.view.current);
      return;
    }
    const v = await queue.next();
    if (!v?.current) {
      // Antrean habis dan repeat bukan "all": berhenti dengan hormat.
      setPlaying(false);
      return;
    }
    await startAudio(v.current);
  }

  // Selalu menunjuk versi terbaru handleEnded, tanpa memasang ulang effect.
  onEndedRef.current = () => void handleEnded();

  /** Audio gagal diputar. Kalau penyebabnya bisa disembuhkan, coba sekali
   *  dengan URL baru dan lanjut dari posisi terakhir. */
  onAudioErrorRef.current = (msg, code) => {
    const track = usePlayerStore.getState().state.track;
    // Posisi dari engine, yang hanya mencatat posisi saat audionya benar-benar
    // sehat. `positionMs()` pada titik ini sudah kembali 0.
    const posisi = audioEngine.lastGoodPositionMs();
    if (track && bisaDipulihkan(code)) {
      void recoverStream(track, posisi);
      return;
    }
    loadedVideoIdRef.current = null;
    setStatus("error");
    notifyError(msg);
  };

  function toggleAutoplay() {
    setAutoplay((prev) => {
      const next = !prev;
      try {
        localStorage.setItem("kaset.autoplay", next ? "1" : "0");
      } catch {
        // ignore
      }
      return next;
    });
  }

  /** Putar lagu dari halaman Search secara instan, lalu isi radio queue di background bila Autoplay aktif. */
  async function handlePlayFromSearch(track: Track) {
    await handlePlay(track);
    if (!autoplay) return;
    const reqId = ++radioReqIdRef.current;
    void invoke<Track[]>("fetch_related_tracks", {
      videoId: track.videoId,
      title: track.title,
      artist: track.artist,
    })
      .then(async (related) => {
        if (radioReqIdRef.current !== reqId || !related.length) return;
        const existingIds = new Set(queue.view.items.map((it) => it.track.videoId));
        existingIds.add(track.videoId);
        for (const t of related) {
          if (radioReqIdRef.current !== reqId) break;
          if (existingIds.has(t.videoId)) continue;
          existingIds.add(t.videoId);
          await queue.add(t);
        }
      })
      .catch(() => {
        // Silent: gagal ambil rekomendasi tidak boleh mengganggu pemutaran lagu utama.
      });
  }

  /** Ganti antrean dengan isi playlist / koleksi lalu putar mulai dari `startIndex`. */
  async function playTrackList(
    tracks: Track[],
    startIndex: number,
    sourceId: number | "favorites" | null,
  ) {
    if (tracks.length === 0) return;
    // Sinkron di dalam gesture tap — lihat catatan di `togglePlay`.
    audioEngine.unlock();
    try {
      const v = await queue.replace(tracks, startIndex);
      setPlayingSourceId(sourceId);
      if (v?.current) await startAudio(v.current);
    } catch (err) {
      notifyError(errMessage(err, T.errGagalPutarDaftar));
    }
  }

  function handleNavigate(r: Route) {
    setCenterMode(null);
    if (!adaPlayerBar(bp) && r === "library") {
      setSelectedPlaylistId(null);
      setLibTab("Playlist");
    }
    setRoute(r);
  }

  function handleSelectFavorites() {
    setCenterMode(null);
    setSelectedPlaylistId(null);
    setLibTab("Favorit");
    setRoute("library");
  }

  function handleSelectPlaylist(id: number) {
    setCenterMode(null);
    setSelectedPlaylistId(id);
    setLibTab("Playlist");
    setRoute("library");
  }

  /**
   * Buat playlist lalu langsung buka dialog detailnya.
   *
   * Playlist baru dibuat dengan nama sementara karena dialog bisa dibatalkan —
   * kalau batal, `onClose` dialog membuang playlist kosong ini lagi supaya
   * tidak menumpuk bernama "Playlist baru" di sidebar.
   */
  async function handleCreatePlaylist() {
    try {
      const p = await lib.createPlaylist(T.baruPlaylist);
      setSelectedPlaylistId(p.id);
      setLibTab("Playlist");
      setRoute("library");
      detailTersimpanRef.current = false;
      setDetailBaru(true);
      setDetailId(p.id);
    } catch (err) {
      notifyError(errMessage(err, T.errGagalBuatPlaylist));
    }
  }

  async function handleRenamePlaylist(id: number, name: string) {
    try {
      await lib.renamePlaylist(id, name);
    } catch (err) {
      notifyError(errMessage(err, T.errGagalGantiNamaPlaylist));
    }
  }

  async function handleDeletePlaylist(id: number) {
    try {
      await lib.deletePlaylist(id);
      if (selectedPlaylistId === id) {
        setSelectedPlaylistId(null);
        setLibTab("Favorit");
      }
      if (playingSourceId === id) setPlayingSourceId(null);
    } catch (err) {
      notifyError(errMessage(err, T.errGagalHapusPlaylist));
    }
  }

  function cycleRepeat() {
    const order: QueueView["repeat"][] = ["off", "all", "one"];
    const next = order[(order.indexOf(queue.view.repeat) + 1) % order.length];
    void queue.setRepeat(next);
  }

  function togglePlay() {
    // Buka kunci autoplay SINKRON di dalam gesture tap. Tanpa ini, `play()`
    // yang terjadi setelah resolve Rust (2,5-5 detik) ditolak NotAllowedError
    // di WebView Android dan lagu tidak pernah berbunyi.
    audioEngine.unlock();
    if (state.status === "playing") {
      audioEngine.pause();
      setPlaying(false);
    } else if (state.track) {
      // Lagu hasil pemulihan saat start belum dimuat ke <audio>; resolve dulu.
      if (loadedVideoIdRef.current !== state.track.videoId) {
        void startAudio(state.track, state.positionMs);
        return;
      }
      void audioEngine.play();
      setPlaying(true);
    }
  }

  mediaControlsRef.current = {
    toggle: togglePlay,
    next: () => void playNextInQueue(),
    previous: () => void playPreviousInQueue(),
  };

  /**
   * Lompat ke posisi tertentu.
   *
   * UI diperbarui segera supaya bar tidak melompat balik sambil menunggu
   * `timeupdate` berikutnya (yang datang hanya ~4×/detik). Posisi "sehat"
   * di engine ikut diset — kalau tidak, seek ke depan lalu terjadi kegagalan
   * sumber akan memulihkan ke posisi lama, bukan ke tempat user melompat.
   */
  function handleSeek(positionMs: number) {
    const durasi = usePlayerStore.getState().state.durationMs;
    audioEngine.seek(positionMs);
    usePlayerStore.getState().setPosition(positionMs, durasi);
  }

  /** Ubah volume; engine langsung menuruti, store jadi cermin untuk UI.
   *
   *  Penyimpanan ditunda 500 ms: menggeser slider menghasilkan puluhan
   *  perubahan, dan menulis SQLite puluhan kali hanya membebani disk tanpa
   *  manfaat — yang perlu bertahan cuma nilai akhirnya. */
  function handleVolume(volume: number) {
    audioEngine.setVolume(volume);
    usePlayerStore.getState().setVolume(volume);

    if (simpanVolumeRef.current) window.clearTimeout(simpanVolumeRef.current);
    simpanVolumeRef.current = window.setTimeout(() => {
      void invoke("setting_set", { key: "volume", value: String(volume) }).catch(() => {
        // Volume bukan hal krusial: gagal simpan tidak boleh mengganggu.
      });
    }, 500);
  }

  useEffect(() => {
    useSyncStore.getState().init();
    const t = window.setTimeout(() => {
      void useUpdateStore.getState().checkUpdate();
    }, 3000);
    return () => window.clearTimeout(t);
  }, []);

  useEffect(() => {
    if (typeof playingSourceId === "number") {
      recordPlaylistPlay(playingSourceId);
    }
  }, [playingSourceId]);

  useEffect(() => {
    const win = window as Window & { __kasetHandleBack?: () => boolean };
    win.__kasetHandleBack = () => {
      if (fullscreenOpen) {
        setFullscreenOpen(false);
        return true;
      }
      if (createSheetBuka) {
        setCreateSheetBuka(false);
        return true;
      }
      if (profileDrawerBuka) {
        setProfileDrawerBuka(false);
        return true;
      }
      if (walkmanMobileBuka) {
        setWalkmanMobileBuka(false);
        return true;
      }
      if (route === "library" && (selectedPlaylistId !== null || libTab !== "Playlist")) {
        setSelectedPlaylistId(null);
        setLibTab("Playlist");
        return true;
      }
      if (route !== "home") {
        setRoute("home");
        return true;
      }
      return false;
    };
    return () => {
      delete win.__kasetHandleBack;
    };
  }, [
    fullscreenOpen,
    createSheetBuka,
    profileDrawerBuka,
    walkmanMobileBuka,
    route,
    selectedPlaylistId,
    libTab,
  ]);

  async function handlePlayPlaylist(id: number) {
    try {
      const tracks = await invoke<Track[]>("playlist_tracks", { id });
      if (tracks.length > 0) {
        void playTrackList(tracks, 0, id);
      } else {
        handleSelectPlaylist(id);
      }
    } catch (e) {
      console.error("gagal memutar playlist:", e);
      handleSelectPlaylist(id);
    }
  }

  const playingSourceLabel =
    playingSourceId === "favorites"
      ? "LAGU DISUKAI"
      : typeof playingSourceId === "number"
        ? (lib.playlists.find((p) => p.id === playingSourceId)?.name ?? "PLAYLIST")
        : "ANTREAN";

  const mobileHeaderTitle =
    route === "home"
      ? T.navHome
      : route === "search"
        ? T.navCari
        : route === "library"
          ? T.navLibrary
          : route === "stats"
            ? T.navStats
            : route === "settings"
              ? T.navPengaturan
              : "KASET";

  return (
    <div
      style={{
        display: "flex",
        flexDirection: "column",
        height: "100%",
        overflow: "hidden",
      }}
    >
      <UpdateBanner />
      {/* Tiga area scroll independen: sidebar, tengah, panel kanan. Halaman
          secara keseluruhan TIDAK scroll — kalau iya, player bar ikut tergeser
          dan sidebar kehilangan posisinya (DESIGN-LAYOUT bagian 1). */}
      <div
        style={{
          display: "grid",
          // Panel kanan hanya jadi KOLOM di layar ≥1200px. Di bawah itu ia
          // menimpa (overlay) — menyempitkan tengahnya membuat daftar lagu
          // terlalu sempit untuk dibaca (DESIGN-LAYOUT §8).
          gridTemplateColumns: !isWide
            ? "minmax(0, 1fr)"
            : `var(${sidebarRel ? "--sidebar-rel-w" : "--sidebar-w"}) minmax(0, 1fr)${
                queueOpen && !overlayPanel ? " var(--queue-w)" : ""
              }`,
          position: overlayPanel ? "relative" : undefined,
          flex: 1,
          minHeight: 0,
          overflow: "hidden",
        }}
      >
        {isWide && (
          <Sidebar
            rel={sidebarRel}
            route={route}
            onNavigate={handleNavigate}
            playlists={lib.playlists}
            favorites={lib.favorites}
            selectedPlaylistId={selectedPlaylistId}
            playingPlaylistId={
              state.status === "playing" && typeof playingSourceId === "number"
                ? playingSourceId
                : null
            }
            onSelectPlaylist={handleSelectPlaylist}
            onSelectFavorites={handleSelectFavorites}
            onCreatePlaylist={handleCreatePlaylist}
            onImportPlaylist={() => setImportBuka(true)}
            onOpenMix={() => setMixBuka(true)}
            onRenamePlaylist={handleRenamePlaylist}
            onEditPlaylist={(id) => {
              setDetailBaru(false);
              setDetailId(id);
            }}
            onDeletePlaylist={handleDeletePlaylist}
          />
        )}

        {/* minWidth 0 wajib: tanpa itu kolom tengah menolak menyusut dan
            memaksa scroll horizontal saat panel kanan dibuka. */}
        <main
          ref={mainRef}
          style={{
            minWidth: 0,
            height: "100%",
            minHeight: 0,
            overflowY: centerMode ? "hidden" : "auto",
            overflowX: "hidden",
            display: "flex",
            flexDirection: "column",
            flex: 1,
          }}
        >
          {centerMode === "kaset" ? (
            <Suspense
              fallback={
                <div
                  style={{ padding: 24, color: "var(--ink-muted)", fontFamily: "var(--font-mono)" }}
                >
                  {T.memuatDeckKaset}
                </div>
              }
            >
              <KasetMode
                state={state}
                onToggle={togglePlay}
                onNext={() => void playNextInQueue()}
                onPrevious={() => void playPreviousInQueue()}
                onSeek={handleSeek}
              />
            </Suspense>
          ) : centerMode === "lyrics" ? (
            <Suspense
              fallback={
                <div
                  style={{ padding: 24, color: "var(--ink-muted)", fontFamily: "var(--font-mono)" }}
                >
                  {T.memuatLirik}
                </div>
              }
            >
              <LyricsView
                track={state.track}
                isPlaying={state.status === "playing"}
                onSeek={handleSeek}
                onLyricsLoaded={setCachedLyrics}
                onOpenFullscreen={() => setFullscreenOpen(true)}
              />
            </Suspense>
          ) : (
            <>
              {!adaPlayerBar(bp) && (
                <MobileTopHeader
                  title={mobileHeaderTitle}
                  subtitle="KASET // TERMINAL"
                  onOpenProfile={() => setProfileDrawerBuka(true)}
                />
              )}
              {route === "home" && (
                <HomePage
                  playlists={lib.playlists}
                  favorites={lib.favorites}
                  history={lib.history}
                  activeVideoId={state.track?.videoId ?? null}
                  onPlayTrack={handlePlay}
                  onPlayTracks={(tracks, startIdx) => void playTrackList(tracks, startIdx, null)}
                  onPlayPlaylist={(id) => void handlePlayPlaylist(id)}
                  onOpenPlaylist={handleSelectPlaylist}
                  onOpenFavorites={handleSelectFavorites}
                  onGoSearch={() => setRoute("search")}
                />
              )}
              {route === "search" && (
                <Search
                  onPlay={(t) => void handlePlayFromSearch(t)}
                  onQueue={(t) => void queue.add(t)}
                  onFavorite={(t) => void lib.toggleFavorite(t)}
                  favoriteIds={new Set(lib.favorites.map((f) => f.videoId))}
                  onAddToPlaylist={(t) => setPickTarget(t)}
                  activeVideoId={state.track?.videoId ?? null}
                  query={query}
                  setQuery={setQuery}
                />
              )}
              {route === "library" && (
                <Library
                  tab={libTab}
                  setTab={setLibTab}
                  lib={lib}
                  isWide={isWide}
                  scrollContainerRef={mainRef}
                  selectedPlaylistId={selectedPlaylistId}
                  onSelectPlaylist={setSelectedPlaylistId}
                  activeVideoId={state.track?.videoId ?? null}
                  isPlaying={state.status === "playing"}
                  playingSourceId={playingSourceId}
                  shuffle={queue.view.shuffle}
                  onToggleShuffle={() => void queue.setShuffle(!queue.view.shuffle)}
                  onTogglePlay={togglePlay}
                  onPlayTracks={(tracks, startIdx, srcId) =>
                    void playTrackList(tracks, startIdx, srcId)
                  }
                  onQueue={(t) => void queue.add(t)}
                  onPickPlaylist={(t) => setPickTarget(t)}
                  onEditPlaylist={(id) => {
                    setDetailBaru(false);
                    setDetailId(id);
                  }}
                  onRenamePlaylist={handleRenamePlaylist}
                  onDeletePlaylist={handleDeletePlaylist}
                  onGoSearch={() => setRoute("search")}
                  onOpenMix={() => setMixBuka(true)}
                />
              )}
              {route === "stats" && <Stats />}
              {route === "settings" && <Settings onLibraryChanged={() => void lib.refreshAll()} />}
              {/* Fallback jika route "queue" dipanggil dari mobile */}
              {route === "queue" && (
                <Suspense fallback={null}>
                  <KasetMode
                    state={state}
                    onToggle={togglePlay}
                    onNext={() => void playNextInQueue()}
                    onPrevious={() => void playPreviousInQueue()}
                    onSeek={handleSeek}
                  />
                </Suspense>
              )}
            </>
          )}
        </main>

        {queueOpen && (isWide || sheetPanel) && (
          <>
            {/* Bottom sheet (<600px): latar gelap menutup panel saat diketuk. */}
            {sheetPanel && (
              <div
                onClick={() => setQueueOpen(false)}
                aria-hidden="true"
                style={{
                  position: "fixed",
                  inset: 0,
                  background: "rgba(0,0,0,0.5)",
                  zIndex: 44,
                }}
              />
            )}
            {/* Panel kanan: kolom grid di ≥1200px; overlay di 600–1199px;
                bottom sheet di <600px (DESIGN-LAYOUT §8). Pembungkus ini
                memastikan panel overlay tidak menjadi item grid implisit. */}
            <div
              style={
                sheetPanel
                  ? {
                      position: "fixed",
                      left: 0,
                      right: 0,
                      bottom: 0,
                      height: "70vh",
                      zIndex: 45,
                      display: "flex",
                      flexDirection: "column",
                      minHeight: 0,
                      borderTop: "1px solid var(--line-strong)",
                    }
                  : overlayPanel
                    ? {
                        position: "absolute",
                        top: 0,
                        right: 0,
                        bottom: 0,
                        width: "var(--queue-w)",
                        maxWidth: "100%",
                        zIndex: 25,
                        display: "flex",
                        flexDirection: "column",
                        minHeight: 0,
                        boxShadow: "-8px 0 24px rgba(0,0,0,0.25)",
                      }
                    : { display: "flex", flexDirection: "column", minHeight: 0 }
              }
            >
              <RightPanel
                onClose={() => setQueueOpen(false)}
                playerState={state}
                view={queue.view}
                autoplay={autoplay}
                onToggleAutoplay={toggleAutoplay}
                onPlayIndex={(pos) => void playQueueIndex(pos)}
                onRemove={(pos) => void queue.remove(pos)}
                onMove={(from, to) => void queue.move(from, to)}
                onClear={() => {
                  audioEngine.pause();
                  loadedVideoIdRef.current = null;
                  setTrack(null);
                  setPlayingSourceId(null);
                  void queue.clear();
                }}
                onToggleShuffle={() => void queue.setShuffle(!queue.view.shuffle)}
                onToggleShufflePintar={() => void queue.setShufflePintar(!queue.view.shufflePintar)}
                onCycleRepeat={cycleRepeat}
                onFavorite={(t) => void lib.toggleFavorite(t)}
                isFavorite={Boolean(
                  state.track && lib.favorites.some((f) => f.videoId === state.track?.videoId),
                )}
              />
            </div>
          </>
        )}
      </div>

      {adaPlayerBar(bp) ? (
        <>
          {menyiapkanPemutar && (
            <div
              role="status"
              style={{
                display: "flex",
                alignItems: "center",
                gap: 10,
                padding: "6px var(--s-4)",
                background: "var(--accent)",
                color: "var(--accent-ink)",
                fontFamily: "var(--font-mono)",
                fontSize: 11,
                letterSpacing: "0.08em",
                flex: "0 0 auto",
              }}
            >
              <span>{T.menyiapkanPemutar}</span>
              <span style={{ opacity: 0.7, fontSize: 10, letterSpacing: 0 }}>
                {T.menyiapkanPemutarHint}
              </span>
            </div>
          )}
          <PlayerBar
            state={state}
            onToggle={togglePlay}
            onNext={() => void playNextInQueue()}
            onPrevious={() => void playPreviousInQueue()}
            onSeek={handleSeek}
            onVolume={handleVolume}
            onToggleFavorite={() => {
              if (state.track) void lib.toggleFavorite(state.track);
            }}
            onToggleShuffle={() => void queue.setShuffle(!queue.view.shuffle)}
            onCycleRepeat={cycleRepeat}
            isFavorite={Boolean(
              state.track && lib.favorites.some((f) => f.videoId === state.track?.videoId),
            )}
            shuffle={queue.view.shuffle}
            shufflePintar={queue.view.shufflePintar}
            repeat={queue.view.repeat}
            onToggleKaset={() => setCenterMode((prev) => (prev === "kaset" ? null : "kaset"))}
            onToggleLyrics={() => setCenterMode((prev) => (prev === "lyrics" ? null : "lyrics"))}
            onToggleQueue={toggleQueue}
            onOpenFullscreen={() => setFullscreenOpen(true)}
            kasetActive={centerMode === "kaset"}
            lyricsActive={centerMode === "lyrics"}
            queueOpen={queueOpen}
          />
        </>
      ) : (
        <>
          <MobileMiniPlayer
            track={state.track}
            playing={state.status === "playing"}
            positionMs={state.positionMs}
            durationMs={state.durationMs}
            isFavorite={
              state.track ? lib.favorites.some((f) => f.videoId === state.track?.videoId) : false
            }
            onToggleFavorite={() => {
              if (state.track) void lib.toggleFavorite(state.track);
            }}
            onToggle={togglePlay}
            onOpen={() => setWalkmanMobileBuka(true)}
            onNext={() => void playNextInQueue()}
            onPrevious={() => void playPreviousInQueue()}
          />
          <MobileBottomNav
            route={route}
            onNavigate={handleNavigate}
            onOpenCreate={() => setCreateSheetBuka(true)}
          />
        </>
      )}

      {/* Tactical Walkman Sheet untuk Mobile/Portrait */}
      {walkmanMobileBuka && (
        <TacticalWalkmanSheet
          buka={walkmanMobileBuka}
          onTutup={() => setWalkmanMobileBuka(false)}
          state={state}
          queue={queue.view.items}
          sourceLabel={playingSourceLabel}
          isFavorite={
            state.track ? lib.favorites.some((f) => f.videoId === state.track?.videoId) : false
          }
          onToggleFavorite={() => {
            if (state.track) void lib.toggleFavorite(state.track);
          }}
          onToggle={togglePlay}
          onNext={() => void playNextInQueue()}
          onPrevious={() => void playPreviousInQueue()}
          onSeek={handleSeek}
          repeatMode={queue.view.repeat}
          onCycleRepeat={() => {
            const nextMode =
              queue.view.repeat === "off" ? "all" : queue.view.repeat === "all" ? "one" : "off";
            void queue.setRepeat(nextMode);
          }}
          shuffleMode={!queue.view.shuffle ? "off" : queue.view.shufflePintar ? "smart" : "random"}
          onCycleShuffle={() => {
            if (!queue.view.shuffle) {
              void queue.setShuffle(true);
              void queue.setShufflePintar(false);
            } else if (!queue.view.shufflePintar) {
              void queue.setShufflePintar(true);
            } else {
              void queue.setShuffle(false);
              void queue.setShufflePintar(false);
            }
          }}
          onClearQueue={() => void queue.clear()}
          onJumpQueue={(idx) => void playQueueIndex(idx)}
          onMoveQueue={(from, to) => void queue.move(from, to)}
          onRemoveQueue={(idx) => void queue.remove(idx)}
        />
      )}

      <MobileProfileDrawer
        buka={profileDrawerBuka}
        onTutup={() => setProfileDrawerBuka(false)}
        activeRoute={route}
        onNavigate={handleNavigate}
        totalTracks={lib.playlists.reduce((acc, p) => acc + p.trackCount, 0)}
        totalPlaylists={lib.playlists.length}
      />

      <TacticalBottomSheet
        buka={createSheetBuka}
        onTutup={() => setCreateSheetBuka(false)}
        judul="BUAT PLAYLIST"
        subjudul="PILIH METODE"
      >
        <div style={{ display: "flex", flexDirection: "column", gap: "var(--s-2)" }}>
          <button
            type="button"
            className="k-btn k-btn-accent"
            style={{ width: "100%", padding: "12px", textAlign: "left" }}
            onClick={() => {
              setCreateSheetBuka(false);
              void handleCreatePlaylist();
            }}
          >
            + PLAYLIST BARU KOSONG
          </button>
          <button
            type="button"
            className="k-btn"
            style={{ width: "100%", padding: "12px", textAlign: "left" }}
            onClick={() => {
              setCreateSheetBuka(false);
              setImportBuka(true);
            }}
          >
            ↓ IMPORT PLAYLIST YOUTUBE
          </button>
          <button
            type="button"
            className="k-btn"
            style={{ width: "100%", padding: "12px", textAlign: "left" }}
            onClick={() => {
              setCreateSheetBuka(false);
              setMixBuka(true);
            }}
          >
            ⚡ MIX PLAYLIST OTOMATIS
          </button>
        </div>
      </TacticalBottomSheet>
      {/* === SAMPAI SINI === */}

      {fullscreenOpen && (
        <Suspense fallback={null}>
          <FullscreenLyrics
            track={state.track}
            lyricsData={cachedLyrics}
            isPlaying={state.status === "playing"}
            positionMs={state.positionMs}
            durationMs={state.durationMs}
            onSeek={handleSeek}
            onToggle={togglePlay}
            onNext={() => void playNextInQueue()}
            onPrevious={() => void playPreviousInQueue()}
            onClose={() => setFullscreenOpen(false)}
          />
        </Suspense>
      )}

      {/* Toast untuk error ringan (DESIGN.md §5): tidak memblokir UI. */}
      {detailId !== null &&
        (() => {
          const pl = lib.playlists.find((p) => p.id === detailId);
          if (!pl) return null;
          return (
            <PlaylistDetailDialog
              playlist={pl}
              baru={detailBaru}
              onClose={() => {
                const id = detailId;
                // Dibatalkan setelah dibuat otomatis oleh + BARU: playlist
                // kosong ini belum berisi apa pun dan namanya masih sementara,
                // jadi dibuang bersama dialognya.
                const buang = detailBaru && !detailTersimpanRef.current && id !== null;
                detailTersimpanRef.current = false;
                setDetailId(null);
                setDetailBaru(false);
                if (buang) void handleDeletePlaylist(id);
              }}
              onSaved={() => {
                detailTersimpanRef.current = true;
                void lib.refreshPlaylists();
              }}
            />
          );
        })()}

      {importBuka && (
        <ImportDialog
          onClose={() => setImportBuka(false)}
          onSelesai={(id) => {
            void lib.refreshPlaylists();
            setSelectedPlaylistId(id);
            setLibTab("Playlist");
            setRoute("library");
          }}
        />
      )}

      {mixBuka && (
        <MixPlaylistDialog
          playlists={lib.playlists}
          favorites={lib.favorites}
          onClose={() => setMixBuka(false)}
          fetchPlaylistTracks={(id) => lib.playlistTracks(id)}
          onPlayMix={(tracks) => {
            if (tracks.length > 0) {
              void playTrackList(tracks, 0, null);
              notifyInfo(T.toastMemutarMix(tracks.length), 3000);
            }
          }}
          onCreatePlaylistWithTracks={async (name, tracks) => {
            const newPl = await lib.createPlaylist(name);
            for (const t of tracks) {
              await lib.addToPlaylist(newPl.id, t);
            }
            await lib.refreshPlaylists();
          }}
        />
      )}

      {pickTarget && (
        <PlaylistPicker
          track={pickTarget}
          playlists={lib.playlists}
          onClose={() => setPickTarget(null)}
          onPick={async (id) => {
            await lib.addToPlaylist(id, pickTarget);
            setPickTarget(null);
            notifyInfo(T.toastDitambahkanKePlaylist, 2500);
          }}
          onCreate={async (name) => {
            const p = await lib.createPlaylist(name);
            await lib.addToPlaylist(p.id, pickTarget);
            setPickTarget(null);
            notifyInfo(T.toastDitambahkanKePlaylist, 2500);
          }}
        />
      )}

      {toast && (
        <div
          role="status"
          style={{
            position: "fixed",
            bottom: 92,
            left: "50%",
            transform: "translateX(-50%)",
            zIndex: 50,
            maxWidth: "min(520px, 90vw)",
            pointerEvents: "none",
          }}
        >
          {/* Bentuk strip: kotak status + teks mono (hijau/kuning untuk sukses, merah untuk galat). */}
          <div className={`toast-box ${toast.kind === "error" ? "is-error" : "is-ok"}`}>
            <span className="toast-sq" aria-hidden="true" />
            <span>{toast.message}</span>
          </div>
        </div>
      )}
    </div>
  );
}
