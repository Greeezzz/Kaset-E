import { useEffect, useRef, useState } from "react";
import { invoke, listen, adaTauri } from "../../lib/tauri";
import { currentTheme, setTheme, type Theme } from "../../lib/theme";
import { gridAktif, setGridAktif } from "../../lib/grid";
import {
  T,
  getAppLanguage,
  setAppLanguage,
  subscribeAppLanguage,
  type AppLang,
} from "../../lib/strings";
import { useSetting } from "../../hooks/useSetting";
import { PageHead } from "../../components/PageHead";
import { formatDateTime } from "../../lib/format";
import { formatError } from "../../lib/formatError";
import {
  supabase,
  performFullSync,
  signInWithGoogleOAuth,
  compressAvatarFile,
  type SyncStatus,
} from "../../lib/supabase";
import { useSyncStore } from "../../stores/syncStore";
import { useUpdateStore } from "../../stores/updateStore";
import {
  galatDariCallback,
  kodeDariPayload,
  pecahBagianUrl,
  sesiManualDariInput,
} from "../../lib/oauthGuard";

interface ImportReport {
  favoritesAdded: number;
  playlistsCreated: number;
  tracksAdded: number;
}

type SettingsTab = "appearance" | "data" | "sync" | "all";

/**
 * Settings. Fase 1: menampilkan status katalog (nyata vs mock) supaya user tahu
 * apakah pencarian sudah mengambil data sungguhan atau masih contoh, serta
 * ekspor/impor JSON library.
 */
export function Settings({ onLibraryChanged }: { onLibraryChanged?: () => void }) {
  const [activeTab, setActiveTab] = useState<SettingsTab>("appearance");
  const syncProfile = useSyncStore((s) => s.profile);
  const updateSyncProfile = useSyncStore((s) => s.updateProfile);
  const [profileNameInput, setProfileNameInput] = useState("");
  const [profileSaving, setProfileSaving] = useState(false);
  const avatarInputRef = useRef<HTMLInputElement | null>(null);
  const updateCurrentVersion = useUpdateStore((s) => s.currentVersion);
  const updateAvailable = useUpdateStore((s) => s.available);
  const updateChecking = useUpdateStore((s) => s.checking);
  const updateStatusText = useUpdateStore((s) => s.statusText);
  const checkUpdate = useUpdateStore((s) => s.checkUpdate);
  const openUpdateDownload = useUpdateStore((s) => s.openUpdateDownload);
  const [catalogLive, setCatalogLive] = useState<boolean | null>(null);
  const [trackCount, setTrackCount] = useState<number | null>(null);
  const [theme, setThemeState] = useState<Theme>(() => currentTheme());
  const [gridOn, setGridOn] = useState<boolean>(() => gridAktif());
  const [resolverLive, setResolverLive] = useState<boolean | null>(null);
  const [backupMsg, setBackupMsg] = useState<{ text: string; error?: boolean } | null>(null);
  const [backupBusy, setBackupBusy] = useState(false);
  const importInputRef = useRef<HTMLInputElement | null>(null);

  const [modeNp, setModeNp] = useSetting<"standar" | "kaset">("nowplaying.mode", "standar", {
    deserialize: (raw) => (raw === "kaset" ? "kaset" : "standar"),
  });
  const [appLang, setAppLangState] = useState<AppLang>(() => getAppLanguage());

  useEffect(() => {
    return subscribeAppLanguage((l) => setAppLangState(l));
  }, []);

  // Cloud Sync Supabase (Fase 6)
  const [syncStatus, setSyncStatus] = useState<SyncStatus>({
    isLoggedIn: false,
    userEmail: null,
    lastSyncAt: null,
    isSyncing: false,
    error: null,
  });
  const [authEmail, setAuthEmail] = useState("");
  const [authPassword, setAuthPassword] = useState("");
  const [authMode, setAuthMode] = useState<"login" | "register">("login");
  const [authBusy, setAuthBusy] = useState(false);
  const [authMsg, setAuthMsg] = useState<{ text: string; error?: boolean } | null>(null);
  const [manualTokenInput, setManualTokenInput] = useState("");
  const [showManualToken, setShowManualToken] = useState(false);
  const lastProcessedOAuthRef = useRef<string | null>(null);

  async function processAuthHash(hashString: string, sumber: "deep-link" | "manual" = "deep-link") {
    const raw = hashString.trim();
    if (!raw || lastProcessedOAuthRef.current === raw) return;
    lastProcessedOAuthRef.current = raw;
    try {
      setAuthBusy(true);
      setAuthMsg({ text: "Callback diterima, memproses sesi..." });

      const errDesc = galatDariCallback(raw);
      if (errDesc) {
        setAuthMsg({ text: T.authGagalLogin(errDesc), error: true });
        return;
      }

      let sessionUserEmail: string | null = null;

      if (sumber === "deep-link") {
        // Deep link / event native datang dari luar aplikasi: HANYA `code`
        // yang boleh diproses. Token mentah di sini berarti ada pihak luar
        // yang mencoba menyuntikkan sesi ke akun lain — tolak.
        const kode = kodeDariPayload(raw);
        if (!kode) {
          setAuthMsg({ text: T.authKodeTidakAda, error: true });
          return;
        }
        const { data, error } = await supabase.auth.exchangeCodeForSession(kode);
        if (error) {
          setAuthMsg({ text: T.authGagalLogin(error.message), error: true });
          return;
        }
        sessionUserEmail = data?.session?.user?.email ?? null;
      } else {
        // Jalur input manual: user menempel sendiri URL/hash dari address bar,
        // jadi token mentah masih boleh dipakai. Jangan pakai jalur ini untuk
        // data dari deep link / event.
        const { accessToken, refreshToken } = sesiManualDariInput(raw);
        // Input manual boleh berupa URL apa pun yang ditempel user, jadi
        // `code` diambil longgar (tidak lewat aturan deep link).
        const { query, hash } = pecahBagianUrl(raw);
        const authCode = (query.get("code") ?? hash.get("code") ?? "").trim() || null;

        if (accessToken && refreshToken) {
          const { data, error } = await supabase.auth.setSession({
            access_token: accessToken,
            refresh_token: refreshToken,
          });
          if (error) {
            setAuthMsg({ text: T.authGagalLogin(error.message), error: true });
            return;
          }
          sessionUserEmail = data?.session?.user?.email ?? null;
        } else if (authCode) {
          const { data, error } = await supabase.auth.exchangeCodeForSession(authCode);
          if (error) {
            setAuthMsg({ text: T.authGagalLogin(error.message), error: true });
            return;
          }
          sessionUserEmail = data?.session?.user?.email ?? null;
        } else {
          setAuthMsg({ text: T.authTokenTidakAda, error: true });
          return;
        }
      }

      setSyncStatus((s) => ({
        ...s,
        isLoggedIn: true,
        userEmail: sessionUserEmail,
      }));
      setAuthMsg({ text: T.authBerhasilGoogle });
      setShowManualToken(false);
      setManualTokenInput("");
      void handleSync();
    } catch (e) {
      console.error("Gagal parse token:", e);
      setAuthMsg({ text: T.authGagalToken, error: true });
    } finally {
      setAuthBusy(false);
    }
  }

  // Ref fungsi terbaru: effect langganan OAuth di bawah cukup dipasang sekali,
  // tidak perlu berlangganan ulang tiap render saat identitas fungsi berganti.
  const processAuthHashRef = useRef(processAuthHash);
  processAuthHashRef.current = processAuthHash;

  async function ekspor() {
    setBackupBusy(true);
    setBackupMsg(null);
    try {
      const json = await invoke<string>("export_library");
      const blob = new Blob([json], { type: "application/json" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      const tanggal = new Date().toISOString().slice(0, 10);
      a.href = url;
      a.download = `kaset-library-${tanggal}.json`;
      a.click();
      URL.revokeObjectURL(url);
      setBackupMsg({ text: T.eksporBerhasil });
    } catch {
      setBackupMsg({ text: T.eksporGagal, error: true });
    } finally {
      setBackupBusy(false);
    }
  }

  async function impor(file: File) {
    setBackupBusy(true);
    setBackupMsg(null);
    try {
      const json = await file.text();
      const rep = await invoke<ImportReport>("import_library", { json });
      setBackupMsg({
        text: T.imporHasil(rep.favoritesAdded, rep.playlistsCreated, rep.tracksAdded),
      });
      onLibraryChanged?.();
    } catch (err) {
      const msg =
        err && typeof err === "object" && "message" in err && typeof err.message === "string"
          ? err.message
          : T.imporGagal;
      setBackupMsg({ text: msg, error: true });
    } finally {
      setBackupBusy(false);
    }
  }

  useEffect(() => {
    if (!adaTauri()) {
      setCatalogLive(false);
      return;
    }
    let cancelled = false;

    // Katalog di-upgrade di background saat app start, jadi status bisa berubah
    // dari mock ke nyata. Polling singkat lebih jujur daripada sekali baca.
    const check = async () => {
      try {
        const live = await invoke<boolean>("catalog_status");
        if (!cancelled) setCatalogLive(live);
        return live;
      } catch {
        if (!cancelled) setCatalogLive(false);
        return false;
      }
    };

    void check();
    void invoke<number>("tracks_count")
      .then(setTrackCount)
      .catch(() => setTrackCount(null));

    // Resolver di-upgrade di background (termasuk mengunduh yt-dlp sekali),
    // jadi statusnya dipantau sampai berubah.
    const checkResolver = () =>
      invoke<boolean>("resolver_status")
        .then((live) => {
          setResolverLive(live);
          return live;
        })
        .catch(() => {
          setResolverLive(false);
          return false;
        });
    void checkResolver();
    const resolverTimer = setInterval(async () => {
      if (await checkResolver()) clearInterval(resolverTimer);
    }, 2000);
    const resolverGiveUp = setTimeout(() => {
      clearInterval(resolverTimer);
      setResolverLive((v) => v ?? false);
    }, 60_000);

    const timer = setInterval(async () => {
      if (await check()) clearInterval(timer);
    }, 1500);
    const giveUp = setTimeout(() => clearInterval(timer), 20_000);

    return () => {
      cancelled = true;
      clearInterval(timer);
      clearTimeout(giveUp);
      clearInterval(resolverTimer);
      clearTimeout(resolverGiveUp);
    };
  }, []);

  useEffect(() => {
    if (!adaTauri()) return;

    // Periksa status auth Supabase
    void supabase.auth.getSession().then(({ data: { session } }) => {
      setSyncStatus((s) => ({
        ...s,
        isLoggedIn: !!session?.user,
        userEmail: session?.user?.email ?? null,
      }));
    });

    void invoke<string | null>("setting_get", { key: "last_sync_at" })
      .then((v) => {
        if (v) setSyncStatus((s) => ({ ...s, lastSyncAt: Number(v) }));
      })
      .catch(() => {});

    // Tangkap token dari server local callback OAuth (port 3000)
    let offOAuth: (() => void) | null = null;
    if (adaTauri()) {
      void listen("oauth://token", (payload: string) => {
        try {
          const parsed = JSON.parse(payload) as { hash?: string };
          if (parsed.hash) {
            void processAuthHashRef.current(parsed.hash);
          }
        } catch (e) {
          console.error("Gagal parse token OAuth payload:", e);
        }
      }).then((un) => {
        offOAuth = un;
      });
    }

    type KasetOAuthWindow = Window & { __KASET_PENDING_OAUTH__?: string | null };

    const checkWindowOAuth = () => {
      const w = window as KasetOAuthWindow;
      if (w.__KASET_PENDING_OAUTH__) {
        const pending = w.__KASET_PENDING_OAUTH__;
        w.__KASET_PENDING_OAUTH__ = null;
        void processAuthHashRef.current(pending);
      }
    };

    const checkRustOAuth = () => {
      void invoke<string | null>("take_pending_oauth_url")
        .then((url) => {
          if (url) void processAuthHashRef.current(url);
        })
        .catch(() => {});
    };

    const onNativeOAuth = (e: Event) => {
      const detail = (e as CustomEvent<string>).detail;
      const w = window as KasetOAuthWindow;
      if (w.__KASET_PENDING_OAUTH__ === detail) {
        w.__KASET_PENDING_OAUTH__ = null;
      }
      if (detail) void processAuthHashRef.current(detail);
    };

    window.addEventListener("kaset:oauth-url", onNativeOAuth);
    checkWindowOAuth();
    checkRustOAuth();

    let resumeTimer: number | null = null;
    const onResume = () => {
      if (document.visibilityState === "hidden") return;
      checkWindowOAuth();
      checkRustOAuth();
      if (resumeTimer) window.clearTimeout(resumeTimer);
      resumeTimer = window.setTimeout(() => {
        checkWindowOAuth();
        checkRustOAuth();
      }, 500);
    };

    window.addEventListener("focus", onResume);
    document.addEventListener("visibilitychange", onResume);
    const pollTimer = window.setInterval(checkWindowOAuth, 500);

    return () => {
      if (offOAuth) offOAuth();
      if (resumeTimer) window.clearTimeout(resumeTimer);
      window.clearInterval(pollTimer);
      window.removeEventListener("kaset:oauth-url", onNativeOAuth);
      window.removeEventListener("focus", onResume);
      document.removeEventListener("visibilitychange", onResume);
    };
  }, []);

  async function handleGoogleLogin() {
    setAuthBusy(true);
    setAuthMsg(null);
    try {
      let redirectTo: string | undefined;
      if (adaTauri()) {
        let info: { port: number; nonce: string } | null = null;
        try {
          info = await invoke<{ port: number; nonce: string } | null>("start_oauth_server", {
            lang: getAppLanguage(),
          });
        } catch (err) {
          // Port 3000 bisa diduduki proses lain. Kalau error ini ditelan,
          // browser tetap dibuka dan callback tidak pernah datang tanpa
          // penjelasan apa pun ke pengguna.
          throw new Error(`${T.authGagalListener} (${formatError(err)})`, { cause: err });
        }
        if (info?.port) redirectTo = `http://127.0.0.1:${info.port}`;
      }
      const res = await signInWithGoogleOAuth(redirectTo);
      if (res.error) throw new Error(res.error);
      if (res.url) {
        if (adaTauri()) {
          await invoke("plugin:opener|open_url", { url: res.url });
        } else {
          window.open(res.url, "_blank");
        }
        setAuthMsg({ text: T.authBrowserDibuka });
      }
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : T.authGagalBuka;
      setAuthMsg({ text: msg, error: true });
    } finally {
      setAuthBusy(false);
    }
  }

  async function handleAuthSubmit(e: React.FormEvent) {
    e.preventDefault();
    if (!authEmail || !authPassword) return;
    setAuthBusy(true);
    setAuthMsg(null);
    try {
      if (authMode === "login") {
        const { data, error } = await supabase.auth.signInWithPassword({
          email: authEmail,
          password: authPassword,
        });
        if (error) throw error;
        setSyncStatus((s) => ({
          ...s,
          isLoggedIn: true,
          userEmail: data.user?.email ?? null,
        }));
        setAuthMsg({ text: T.authBerhasilMasuk });
        void handleSync();
      } else {
        const { data, error } = await supabase.auth.signUp({
          email: authEmail,
          password: authPassword,
        });
        if (error) throw error;
        setAuthMsg({
          text: data.session ? T.authAkunDibuat : T.authAkunDidaftarkan,
        });
        if (data.session) {
          setSyncStatus((s) => ({
            ...s,
            isLoggedIn: true,
            userEmail: data.user?.email ?? null,
          }));
        }
      }
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : T.authGagal;
      setAuthMsg({ text: msg, error: true });
    } finally {
      setAuthBusy(false);
    }
  }

  async function handleLogout() {
    setAuthBusy(true);
    try {
      await supabase.auth.signOut();
      setSyncStatus((s) => ({
        ...s,
        isLoggedIn: false,
        userEmail: null,
      }));
      setAuthMsg({ text: T.authBerhasilKeluar });
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : T.authGagalLogout;
      setAuthMsg({ text: msg, error: true });
    } finally {
      setAuthBusy(false);
    }
  }

  async function handleSync() {
    setSyncStatus((s) => ({ ...s, isSyncing: true, error: null }));
    try {
      const res = await performFullSync();
      const now = Date.now();
      if (adaTauri()) {
        await invoke("setting_set", { key: "last_sync_at", value: String(now) });
      }
      setSyncStatus((s) => ({
        ...s,
        isSyncing: false,
        lastSyncAt: now,
      }));
      const base = T.syncSelesai(res.playlistsSynced, res.favoritesSynced);
      setAuthMsg({
        text: res.warnings.length
          ? `${base} ${T.syncPeringatan(res.warnings.length, res.warnings[0])}`
          : base,
      });
      if (onLibraryChanged) onLibraryChanged();
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : T.syncGagalUmum;
      setSyncStatus((s) => ({ ...s, isSyncing: false, error: msg }));
      setAuthMsg({ text: T.syncGagal(msg), error: true });
    }
  }

  const statusText =
    catalogLive === null ? T.memeriksa : catalogLive ? T.katalogAktif : T.katalogMock;

  return (
    <section
      className="page-enter"
      style={{ padding: "var(--s-6) var(--s-6) var(--s-8)", minWidth: 0 }}
    >
      <PageHead title={T.pengaturan} meta="SYS//CONFIG" />

      <div
        className="seg-tabs"
        role="tablist"
        aria-label={T.pengaturan}
        style={{ marginBottom: "var(--s-4)" }}
      >
        {(
          [
            { id: "appearance", label: T.setTabTampilan },
            { id: "data", label: T.setTabData },
            { id: "sync", label: T.setTabSync },
            { id: "all", label: T.setTabSemua },
          ] as const
        ).map((tab) => (
          <button
            key={tab.id}
            type="button"
            role="tab"
            aria-selected={activeTab === tab.id}
            aria-pressed={activeTab === tab.id}
            onClick={() => setActiveTab(tab.id)}
            className="seg-tab"
          >
            {tab.label}
          </button>
        ))}
      </div>

      <div className="settings-grid">
        {/* 01 / TAMPILAN — kartu pratinjau tema, grid latar, mode now playing, bahasa aplikasi. */}
        {(activeTab === "all" || activeTab === "appearance") && (
          <Kartu
            no="01"
            judul={`${T.pengaturanTampilan} & ${T.pengaturanTema}`}
            lebar={activeTab !== "all"}
          >
            <div
              className="theme-grid"
              role="radiogroup"
              aria-label={T.pengaturanTema}
              onKeyDown={(e) => {
                if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
                  e.preventDefault();
                  const nextTheme = theme === "light" ? "dark" : "light";
                  setTheme(nextTheme);
                  setThemeState(nextTheme);
                }
              }}
            >
              {(["light", "dark"] as const).map((t) => (
                <button
                  key={t}
                  type="button"
                  role="radio"
                  tabIndex={theme === t ? 0 : -1}
                  aria-checked={theme === t}
                  data-preview={t}
                  className="theme-card"
                  onClick={() => {
                    setTheme(t);
                    setThemeState(t);
                  }}
                >
                  <span className="theme-mini" aria-hidden="true">
                    <span className="theme-mini-accent" />
                    <span className="theme-mini-line" />
                  </span>
                  <span className="theme-name">{t === "light" ? T.temaTerang : T.temaGelap}</span>
                  <span className="theme-sub">{t === "light" ? T.modeTerang : T.modeGelap}</span>
                </button>
              ))}
            </div>

            <Baris
              label={T.pengaturanBahasa}
              hint={T.pengaturanBahasaHint}
              tumpuk
              kontrol={
                <div
                  className="seg-tabs"
                  role="radiogroup"
                  aria-label={T.pengaturanBahasa}
                  onKeyDown={(e) => {
                    if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
                      e.preventDefault();
                      setAppLanguage(appLang === "en" ? "id" : "en");
                    }
                  }}
                >
                  {(["en", "id"] as const).map((l) => (
                    <button
                      key={l}
                      type="button"
                      role="radio"
                      tabIndex={appLang === l ? 0 : -1}
                      aria-checked={appLang === l}
                      aria-pressed={appLang === l}
                      onClick={() => setAppLanguage(l)}
                      className="seg-tab"
                    >
                      {l === "en" ? "ENGLISH" : "INDONESIA"}
                    </button>
                  ))}
                </div>
              }
            />

            <Baris
              label={T.gridLatar}
              hint={T.gridLatarHint}
              kontrol={
                <Saklar
                  aktif={gridOn}
                  label={T.gridLatar}
                  onChange={(v) => {
                    setGridOn(v);
                    setGridAktif(v);
                  }}
                />
              }
            />

            <Baris
              label={T.pengaturanModeNowPlaying}
              hint={T.pengaturanModeHint}
              tumpuk
              kontrol={
                <div
                  className="seg-tabs"
                  role="radiogroup"
                  aria-label={T.pengaturanModeNowPlaying}
                  onKeyDown={(e) => {
                    if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
                      e.preventDefault();
                      setModeNp(modeNp === "standar" ? "kaset" : "standar");
                    }
                  }}
                >
                  {(["standar", "kaset"] as const).map((m) => (
                    <button
                      key={m}
                      type="button"
                      role="radio"
                      tabIndex={modeNp === m ? 0 : -1}
                      aria-checked={modeNp === m}
                      aria-pressed={modeNp === m}
                      onClick={() => setModeNp(m)}
                      className="seg-tab"
                    >
                      {m === "standar" ? T.modeStandar : T.modeKaset}
                    </button>
                  ))}
                </div>
              }
            />
          </Kartu>
        )}

        {/* 02 / CADANGAN & DIAGNOSTIK — status sistem + ekspor/impor. */}
        {(activeTab === "all" || activeTab === "data") && (
          <Kartu no="02" judul={T.pengaturanDiagnostik}>
            <div className="tele-grid">
              <Sel label={T.pengaturanShell} nilai={adaTauri() ? T.shellDesktop : T.shellBrowser} />
              <Sel
                label={T.pengaturanKatalog}
                nilai={statusText}
                nada={catalogLive === null ? undefined : catalogLive ? "ok" : "warn"}
              />
              <Sel
                label={T.pengaturanLaguTersimpan}
                nilai={trackCount === null ? "—" : `${trackCount} ${T.lagu.toLowerCase()}`}
              />
              <Sel
                label={T.pengaturanPemutaran}
                nilai={
                  resolverLive === null
                    ? T.memeriksa
                    : resolverLive
                      ? T.pemutaranAktif
                      : T.pemutaranBelumTersedia
                }
                nada={resolverLive === null ? undefined : resolverLive ? "ok" : "warn"}
              />
            </div>

            <p className="set-hint">{T.laguTersimpanHint}</p>
            {catalogLive === false && <p className="set-hint">{T.katalogMockHint}</p>}
            {resolverLive === false && <p className="set-hint">{T.pemutaranHint}</p>}
            <p className="set-hint">{T.dataLokal}</p>

            <div style={{ display: "flex", gap: "var(--s-2)", flexWrap: "wrap" }}>
              <button
                type="button"
                disabled={backupBusy}
                onClick={() => void ekspor()}
                className="k-btn"
              >
                {T.eksporJson}
              </button>
              <button
                type="button"
                disabled={backupBusy}
                onClick={() => importInputRef.current?.click()}
                className="k-btn"
              >
                {T.imporJson}
              </button>
              <input
                ref={importInputRef}
                type="file"
                accept="application/json,.json"
                style={{ display: "none" }}
                onChange={(e) => {
                  const f = e.target.files?.[0];
                  e.target.value = "";
                  if (f) void impor(f);
                }}
              />
            </div>
            <p className="set-hint">{T.cadanganHint}</p>
            {backupMsg && (
              <p
                role={backupMsg.error ? "alert" : "status"}
                style={{
                  margin: 0,
                  fontSize: 12.5,
                  color: backupMsg.error ? "var(--danger)" : "var(--ok)",
                }}
              >
                {backupMsg.text}
              </p>
            )}
          </Kartu>
        )}

        {/* 03 / AKUN & SINKRON — lebar penuh, di bawah setelan lokal. */}
        {(activeTab === "all" || activeTab === "sync") && (
          <Kartu
            no="03"
            judul={T.pengaturanAkun}
            lebar
            lencana={
              <span
                className="badge-synced"
                style={
                  syncStatus.isLoggedIn
                    ? undefined
                    : { borderColor: "var(--line-strong)", color: "var(--ink-muted)" }
                }
              >
                {syncStatus.isLoggedIn ? T.statusTerhubung : T.statusLokal}
              </span>
            }
          >
            {syncStatus.isLoggedIn ? (
              <div>
                <div
                  style={{
                    display: "flex",
                    alignItems: "center",
                    justifyContent: "space-between",
                    flexWrap: "wrap",
                    gap: "var(--s-3)",
                  }}
                >
                  <div>
                    <div className="tele-label">{T.akunMasukSebagai}</div>
                    <div style={{ display: "flex", alignItems: "center", gap: 12 }}>
                      <div
                        style={{
                          width: 48,
                          height: 48,
                          borderRadius: 0,
                          border: "1px solid var(--line-strong)",
                          background: "var(--surface-2, var(--bg))",
                          overflow: "hidden",
                          display: "grid",
                          placeItems: "center",
                          flexShrink: 0,
                          fontFamily: "var(--font-mono)",
                          fontWeight: 700,
                          fontSize: 18,
                          color: "var(--accent-fg)",
                        }}
                      >
                        {syncProfile?.avatarUrl ? (
                          <img
                            src={syncProfile.avatarUrl}
                            alt={syncProfile.displayName}
                            style={{ width: "100%", height: "100%", objectFit: "cover" }}
                          />
                        ) : (
                          (syncProfile?.displayName || syncStatus.userEmail || "K")
                            .charAt(0)
                            .toUpperCase()
                        )}
                      </div>
                      <div>
                        <div style={{ fontSize: 14, fontWeight: 700 }}>
                          {syncProfile?.displayName || syncStatus.userEmail}
                        </div>
                        <div className="muted" style={{ fontSize: 11.5 }}>
                          {syncStatus.userEmail}
                        </div>
                        {syncStatus.lastSyncAt && (
                          <div className="muted" style={{ fontSize: 11, marginTop: 2 }}>
                            {T.akunTerakhirSinkron(formatDateTime(syncStatus.lastSyncAt, appLang))}{" "}
                            · Auto-Sync aktif
                          </div>
                        )}
                      </div>
                    </div>
                  </div>
                  <div style={{ display: "flex", gap: "var(--s-2)", flexWrap: "wrap" }}>
                    <button
                      type="button"
                      onClick={() => void handleSync()}
                      disabled={syncStatus.isSyncing}
                      className="k-btn k-btn-accent"
                    >
                      {syncStatus.isSyncing ? T.akunMenyinkronkan : T.akunSinkronSekarang}
                    </button>
                    <button
                      type="button"
                      onClick={() => void handleLogout()}
                      disabled={authBusy}
                      className="k-btn"
                      style={{ borderColor: "var(--danger)", color: "var(--danger)" }}
                    >
                      {T.akunKeluar}
                    </button>
                  </div>
                </div>

                {/* Customize Nama & Foto Profil */}
                <div
                  style={{
                    marginTop: "var(--s-3)",
                    paddingTop: "var(--s-3)",
                    borderTop: "1px solid var(--line)",
                    display: "flex",
                    gap: "var(--s-2)",
                    flexWrap: "wrap",
                    alignItems: "center",
                  }}
                >
                  <input
                    ref={avatarInputRef}
                    type="file"
                    accept="image/*"
                    style={{ display: "none" }}
                    onChange={(e) => {
                      const file = e.target.files?.[0];
                      e.target.value = "";
                      if (!file) return;
                      setProfileSaving(true);
                      void compressAvatarFile(file)
                        .then((dataUrl) => updateSyncProfile({ avatarUrl: dataUrl }))
                        .then(() => setAuthMsg({ text: "Foto profil diperbarui.", error: false }))
                        .catch((err) =>
                          setAuthMsg({
                            text: err instanceof Error ? err.message : "Gagal unggah foto profil",
                            error: true,
                          }),
                        )
                        .finally(() => setProfileSaving(false));
                    }}
                  />
                  <input
                    type="text"
                    className="k-input"
                    maxLength={60}
                    placeholder={syncProfile?.displayName || "Nama tampilan"}
                    value={profileNameInput}
                    onChange={(e) => setProfileNameInput(e.target.value)}
                    style={{ flex: "1 1 180px", minWidth: 0 }}
                  />
                  <button
                    type="button"
                    className="k-btn k-btn-xs"
                    disabled={profileSaving}
                    onClick={() => avatarInputRef.current?.click()}
                  >
                    GANTI FOTO
                  </button>
                  <button
                    type="button"
                    className="k-btn k-btn-accent k-btn-xs"
                    disabled={profileSaving || !profileNameInput.trim()}
                    onClick={() => {
                      const nama = profileNameInput.trim();
                      if (!nama) return;
                      setProfileSaving(true);
                      void updateSyncProfile({ displayName: nama })
                        .then(() => {
                          setProfileNameInput("");
                          setAuthMsg({ text: "Nama profil disimpan.", error: false });
                        })
                        .catch((err) =>
                          setAuthMsg({
                            text: err instanceof Error ? err.message : "Gagal simpan profil",
                            error: true,
                          }),
                        )
                        .finally(() => setProfileSaving(false));
                    }}
                  >
                    {profileSaving ? "MENYIMPAN..." : "SIMPAN NAMA"}
                  </button>
                </div>
              </div>
            ) : (
              <div>
                <p className="set-hint" style={{ marginTop: 0 }}>
                  {T.akunLoginHint}
                </p>

                <button
                  type="button"
                  onClick={() => void handleGoogleLogin()}
                  disabled={authBusy}
                  className="k-btn"
                  style={{ width: "100%", gap: 10 }}
                >
                  <svg width="18" height="18" viewBox="0 0 24 24" aria-hidden="true">
                    <path
                      fill="#4285F4"
                      d="M22.56 12.25c0-.78-.07-1.53-.2-2.25H12v4.26h5.92c-.26 1.37-1.04 2.53-2.21 3.31v2.77h3.57c2.08-1.92 3.28-4.74 3.28-8.09z"
                    />
                    <path
                      fill="#34A853"
                      d="M12 23c2.97 0 5.46-.98 7.28-2.66l-3.57-2.77c-.98.66-2.23 1.06-3.71 1.06-2.86 0-5.29-1.93-6.16-4.53H2.18v2.84C3.99 20.53 7.7 23 12 23z"
                    />
                    <path
                      fill="#FBBC05"
                      d="M5.84 14.09c-.22-.66-.35-1.36-.35-2.09s.13-1.43.35-2.09V7.06H2.18C1.43 8.55 1 10.22 1 12s.43 3.45 1.18 4.94l2.85-2.22.81-.63z"
                    />
                    <path
                      fill="#EA4335"
                      d="M12 5.38c1.62 0 3.06.56 4.21 1.64l3.15-3.15C17.45 2.09 14.97 1 12 1 7.7 1 3.99 3.47 2.18 7.06l3.66 2.84c.87-2.6 3.3-4.52 6.16-4.52z"
                    />
                  </svg>
                  {T.akunMasukGoogle}
                </button>

                <button
                  type="button"
                  onClick={() => setShowManualToken((s) => !s)}
                  className="link-quiet"
                  style={{ marginTop: "var(--s-2)", textTransform: "none", letterSpacing: 0 }}
                >
                  {showManualToken ? T.akunManualShow : T.akunManualHide}
                </button>

                {showManualToken && (
                  <div style={{ marginTop: "var(--s-2)" }}>
                    <p className="set-hint">{T.akunManualHint}</p>
                    <div style={{ display: "flex", gap: "var(--s-2)", marginTop: 6 }}>
                      <input
                        type="text"
                        placeholder={T.akunManualPlaceholder}
                        value={manualTokenInput}
                        onChange={(e) => setManualTokenInput(e.target.value)}
                        aria-label={T.akunManualAria}
                        className="k-input"
                        style={{ flex: 1, minWidth: 0 }}
                      />
                      <button
                        type="button"
                        onClick={() => void processAuthHash(manualTokenInput, "manual")}
                        disabled={!manualTokenInput.trim() || authBusy}
                        className="k-btn k-btn-accent"
                      >
                        {T.akunMasuk}
                      </button>
                    </div>
                  </div>
                )}

                <div
                  style={{
                    display: "flex",
                    alignItems: "center",
                    gap: "var(--s-3)",
                    margin: "var(--s-4) 0",
                  }}
                >
                  <span className="sys-head-line" aria-hidden="true" />
                  <span className="tele-label" style={{ flex: "0 0 auto" }}>
                    {T.akunAtauEmail}
                  </span>
                  <span className="sys-head-line" aria-hidden="true" />
                </div>

                <form
                  onSubmit={(e) => void handleAuthSubmit(e)}
                  style={{ display: "flex", flexDirection: "column", gap: "var(--s-2)" }}
                >
                  <div style={{ display: "flex", gap: "var(--s-2)", flexWrap: "wrap" }}>
                    <input
                      type="email"
                      name="email"
                      autoComplete="email"
                      inputMode="email"
                      enterKeyHint="next"
                      autoCapitalize="none"
                      spellCheck={false}
                      placeholder={T.akunEmail}
                      aria-label={T.akunEmail}
                      value={authEmail}
                      onChange={(e) => setAuthEmail(e.target.value)}
                      required
                      className="k-input"
                      style={{ flex: "1 1 200px", minWidth: 0 }}
                    />
                    <input
                      type="password"
                      name="password"
                      autoComplete={authMode === "login" ? "current-password" : "new-password"}
                      enterKeyHint="done"
                      placeholder={T.akunSandi}
                      aria-label={T.akunSandiAria}
                      value={authPassword}
                      onChange={(e) => setAuthPassword(e.target.value)}
                      required
                      minLength={6}
                      className="k-input"
                      style={{ flex: "1 1 200px", minWidth: 0 }}
                    />
                  </div>
                  <div
                    style={{
                      display: "flex",
                      alignItems: "center",
                      gap: "var(--s-3)",
                      flexWrap: "wrap",
                    }}
                  >
                    <button type="submit" disabled={authBusy} className="k-btn k-btn-accent">
                      {authBusy
                        ? T.akunMemproses
                        : authMode === "login"
                          ? T.akunMasuk
                          : T.akunDaftar}
                    </button>
                    <button
                      type="button"
                      onClick={() => {
                        setAuthMode((m) => (m === "login" ? "register" : "login"));
                        setAuthMsg(null);
                      }}
                      className="link-quiet"
                      style={{ textTransform: "none", letterSpacing: 0 }}
                    >
                      {authMode === "login" ? T.akunBelumPunya : T.akunSudahPunya}
                    </button>
                  </div>
                </form>
              </div>
            )}

            {authMsg && (
              <p
                role={authMsg.error ? "alert" : "status"}
                style={{
                  margin: 0,
                  fontSize: 12.5,
                  color: authMsg.error ? "var(--danger)" : "var(--ok)",
                }}
              >
                {authMsg.text}
              </p>
            )}
          </Kartu>
        )}

        {/* 04 / SARAN & MASUKAN + PEMBARUAN APLIKASI */}
        {(activeTab === "all" || activeTab === "data") && (
          <Kartu no="04" judul={T.saranMasukanJudul} lebar={activeTab === "all"}>
            <Baris
              label={`Pembaruan Aplikasi (v${updateCurrentVersion})`}
              hint={
                updateStatusText ??
                "Cek rilis terbaru Kaset dari GitHub Releases (Desktop & Android)."
              }
              kontrol={
                <div style={{ display: "flex", gap: "var(--s-2)", flexWrap: "wrap" }}>
                  {updateAvailable && (
                    <button
                      type="button"
                      className="k-btn k-btn-accent"
                      onClick={() => void openUpdateDownload()}
                    >
                      UNDUH v{updateAvailable.latestVersion}
                    </button>
                  )}
                  <button
                    type="button"
                    className="k-btn"
                    disabled={updateChecking}
                    onClick={() => void checkUpdate({ manual: true })}
                  >
                    {updateChecking ? "MEMERIKSA..." : "CEK PEMBARUAN"}
                  </button>
                </div>
              }
            />
            <Baris
              label={T.saranMasukanLabel}
              hint={T.saranMasukanHint}
              kontrol={
                <button
                  type="button"
                  className="k-btn k-btn-accent"
                  onClick={() => {
                    const url = "https://t.me/grreeedd1";
                    if (adaTauri()) {
                      void invoke("plugin:opener|open_url", { url }).catch(() => {
                        window.open(url, "_blank");
                      });
                    } else {
                      window.open(url, "_blank");
                    }
                  }}
                >
                  {T.bukaTelegram}
                </button>
              }
            />
          </Kartu>
        )}
      </div>

      <p className="muted" style={{ marginTop: "var(--s-6)", fontSize: 12 }}>
        {T.disclaimer}
      </p>
    </section>
  );
}

/** Kartu setelan ber-chamfer dengan kepala bernomor. */
function Kartu({
  no,
  judul,
  lebar = false,
  lencana,
  children,
}: {
  no: string;
  judul: string;
  lebar?: boolean;
  lencana?: React.ReactNode;
  children: React.ReactNode;
}) {
  return (
    <div className={`chamfer-wrap${lebar ? " is-wide" : ""}`}>
      <div className={`chamfer-inner set-card${lebar ? " is-wide" : ""}`}>
        <div className="set-card-head">
          <span className="set-card-title">
            <span aria-hidden="true">{no} // </span>
            {judul}
          </span>
          {lencana}
        </div>
        {children}
      </div>
    </div>
  );
}

/** Baris opsi: label + keterangan di kiri, kontrol di kanan. */
function Baris({
  label,
  hint,
  tumpuk = false,
  kontrol,
}: {
  label: string;
  hint?: string;
  tumpuk?: boolean;
  kontrol: React.ReactNode;
}) {
  return (
    <div className={`set-row${tumpuk ? " is-stack" : ""}`}>
      <div style={{ minWidth: 0 }}>
        <span className="set-label">{label}</span>
        {hint && <span className="set-hint">{hint}</span>}
      </div>
      <div className="set-control">{kontrol}</div>
    </div>
  );
}

/**
 * Saklar industrial. `role="switch"` + `aria-checked` supaya pembaca layar
 * mengumumkan keadaan; kelas `.is-on` hanya mengatur tampilan.
 */
function Saklar({
  aktif,
  label,
  onChange,
}: {
  aktif: boolean;
  label: string;
  onChange: (aktif: boolean) => void;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={aktif}
      aria-label={label}
      className={`ind-toggle${aktif ? " is-on" : ""}`}
      onClick={() => onChange(!aktif)}
    />
  );
}

/** Sel diagnostik: label mono kecil + nilai. */
function Sel({ label, nilai, nada }: { label: string; nilai: string; nada?: "ok" | "warn" }) {
  return (
    <div className="tele-cell">
      <div className="tele-label">{label}</div>
      <div className={`tele-value${nada === "ok" ? " is-ok" : nada === "warn" ? " is-warn" : ""}`}>
        {nilai}
      </div>
    </div>
  );
}
