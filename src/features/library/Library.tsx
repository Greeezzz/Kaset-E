import { useEffect, useMemo, useState } from "react";
import type { RefObject } from "react";
import { EmptyState } from "../../components/EmptyState";
import { PlaylistArt } from "../../components/PlaylistArt";
import { IkonHati, IkonRiwayat } from "../../components/icons";
import { triggerHaptic } from "../../lib/mobileSensors";
import { PlaylistPage } from "./PlaylistPage";
import { PlaylistTable } from "./PlaylistTable";
import type { Playlist, useLibrary } from "../../hooks/useLibrary";
import type { Track } from "../../types";
import { T } from "../../lib/strings";

export type LibraryTab = "Playlist" | "Favorit" | "History";

interface Props {
  tab: LibraryTab;
  setTab: (t: LibraryTab) => void;
  lib: ReturnType<typeof useLibrary>;
  isWide: boolean;
  scrollContainerRef: RefObject<HTMLElement | null>;
  /** Playlist yang dipilih dari sidebar (`null` = Lagu Disukai / Hub Koleksi Mobile). */
  selectedPlaylistId: number | null;
  onSelectPlaylist: (id: number | null) => void;
  activeVideoId?: string | null;
  isPlaying?: boolean;
  /** ID playlist yang sedang aktif diputar (`"favorites"` untuk Lagu Disukai). */
  playingSourceId?: number | "favorites" | null;
  shuffle: boolean;
  onToggleShuffle: () => void;
  onTogglePlay: () => void;
  onPlayTracks: (
    tracks: Track[],
    startIndex: number,
    sourceId: number | "favorites" | null,
  ) => void;
  onQueue: (t: Track) => void;
  onPickPlaylist: (t: Track) => void;
  onEditPlaylist?: (id: number) => void;
  onRenamePlaylist: (id: number, name: string) => Promise<void>;
  onDeletePlaylist: (id: number) => Promise<void>;
  onGoSearch: () => void;
  onOpenMix?: () => void;
}

export function Library({
  tab,
  setTab,
  lib,
  isWide,
  scrollContainerRef,
  selectedPlaylistId,
  onSelectPlaylist,
  activeVideoId = null,
  isPlaying = false,
  playingSourceId = null,
  shuffle,
  onToggleShuffle,
  onTogglePlay,
  onPlayTracks,
  onQueue,
  onPickPlaylist,
  onEditPlaylist,
  onRenamePlaylist,
  onDeletePlaylist,
  onGoSearch,
  onOpenMix,
}: Props) {
  const [detail, setDetail] = useState<Track[]>([]);
  const [loadingDetail, setLoadingDetail] = useState(false);

  const { refreshFavorites, refreshHistory, refreshPlaylists, playlistTracks } = lib;

  const selectedPlaylist = useMemo(
    () =>
      selectedPlaylistId === null
        ? null
        : (lib.playlists.find((p) => p.id === selectedPlaylistId) ?? null),
    [lib.playlists, selectedPlaylistId],
  );

  const playlistVersion = selectedPlaylist
    ? `${selectedPlaylist.id}:${selectedPlaylist.trackCount}:${selectedPlaylist.updatedAt}`
    : null;

  useEffect(() => {
    if (tab === "Favorit") void refreshFavorites();
    if (tab === "History") void refreshHistory();
    if (tab === "Playlist") void refreshPlaylists();
  }, [tab, refreshFavorites, refreshHistory, refreshPlaylists]);

  useEffect(() => {
    if (selectedPlaylistId === null) {
      setDetail([]);
      setLoadingDetail(false);
      return;
    }
    let hidup = true;
    setLoadingDetail(true);
    void playlistTracks(selectedPlaylistId)
      .then((list) => {
        if (hidup) setDetail(list);
      })
      .catch(() => {
        if (hidup) setDetail([]);
      })
      .finally(() => {
        if (hidup) setLoadingDetail(false);
      });
    return () => {
      hidup = false;
    };
  }, [selectedPlaylistId, playlistVersion, playlistTracks]);

  const favoriteIds = useMemo(() => new Set(lib.favorites.map((f) => f.videoId)), [lib.favorites]);

  const backToMobileHub = () => {
    triggerHaptic(8);
    onSelectPlaylist(null);
    setTab("Playlist");
  };

  // Mode HP: halaman Hub Daftar Koleksi saat belum membuka playlist/favorit/riwayat tertentu
  if (!isWide && tab === "Playlist" && selectedPlaylist === null) {
    return (
      <MobileKoleksiHub
        playlists={lib.playlists}
        favoriteCount={lib.favorites.length}
        historyCount={lib.history.length}
        playingSourceId={playingSourceId}
        onOpenFavorites={() => {
          triggerHaptic(8);
          onSelectPlaylist(null);
          setTab("Favorit");
        }}
        onOpenHistory={() => {
          triggerHaptic(8);
          onSelectPlaylist(null);
          setTab("History");
        }}
        onOpenPlaylist={(id) => {
          triggerHaptic(8);
          onSelectPlaylist(id);
          setTab("Playlist");
        }}
        onOpenMix={onOpenMix}
        onGoSearch={onGoSearch}
      />
    );
  }

  // Tampilan Riwayat Putar
  if (tab === "History") {
    return (
      <section
        style={{
          padding: isWide ? "var(--s-6) var(--s-6) var(--s-12)" : "var(--s-3) var(--s-4) 140px",
          minWidth: 0,
        }}
      >
        {!isWide && <MobileBackBar label={T.riwayatPutar} onBack={backToMobileHub} />}

        <header
          style={{
            display: "flex",
            alignItems: "center",
            gap: "var(--s-3)",
            flexWrap: "wrap",
            paddingBottom: "var(--s-4)",
            marginBottom: "var(--s-4)",
            borderBottom: "1px solid var(--line)",
          }}
        >
          {isWide && (
            <button
              type="button"
              onClick={() => {
                onSelectPlaylist(null);
                setTab("Favorit");
              }}
              style={{
                minHeight: 44,
                padding: "0 var(--s-3)",
                border: "1px solid var(--line)",
                fontFamily: "var(--font-mono)",
                fontSize: 11,
                letterSpacing: "0.08em",
                color: "var(--ink)",
              }}
            >
              ← {T.laguDisukai}
            </button>
          )}
          <h1 style={{ fontSize: isWide ? 28 : 20 }}>{T.riwayatPutar}</h1>
          <span style={{ flex: 1, borderTop: "1px solid var(--line)" }} aria-hidden="true" />
          <span className="label">
            {lib.history.length} {T.laguTerakhir}
          </span>
          <button
            type="button"
            onClick={() => {
              if (confirm(T.konfirmasiHapusRiwayat)) void lib.clearHistory();
            }}
            disabled={lib.history.length === 0}
            style={{
              minHeight: 40,
              padding: "0 var(--s-3)",
              border: "1px solid var(--line)",
              fontFamily: "var(--font-mono)",
              fontSize: 11,
              letterSpacing: "0.08em",
              color: lib.history.length === 0 ? "var(--ink-muted)" : "var(--danger)",
              opacity: lib.history.length === 0 ? 0.5 : 1,
            }}
          >
            {T.hapusRiwayatSemua}
          </button>
        </header>

        {lib.history.length === 0 ? (
          <EmptyState title={T.riwayatKosong} hint={T.riwayatKosongHint} />
        ) : (
          <PlaylistTable
            tracks={lib.history}
            scrollContainerRef={scrollContainerRef}
            activeVideoId={activeVideoId}
            isPlaying={isPlaying}
            favoriteIds={favoriteIds}
            onPlayFromIndex={(idx) => onPlayTracks(lib.history, idx, null)}
            onTogglePlay={onTogglePlay}
            onQueue={onQueue}
            onFavorite={(t) => void lib.toggleFavorite(t)}
            onAddToPlaylist={onPickPlaylist}
          />
        )}
      </section>
    );
  }

  const menampilkanPlaylist = tab === "Playlist" && selectedPlaylist !== null;
  const tracksTampil = menampilkanPlaylist ? detail : lib.favorites;
  const sourceId: number | "favorites" = menampilkanPlaylist ? selectedPlaylist.id : "favorites";

  return (
    <div style={{ minWidth: 0, paddingBottom: isWide ? 0 : 120 }}>
      {!isWide && (
        <div style={{ padding: "var(--s-3) var(--s-4) 0" }}>
          <MobileBackBar
            label={menampilkanPlaylist ? selectedPlaylist.name : T.laguDisukai}
            onBack={backToMobileHub}
          />
        </div>
      )}

      <PlaylistPage
        playlist={menampilkanPlaylist ? selectedPlaylist : null}
        tracks={tracksTampil}
        loading={menampilkanPlaylist ? loadingDetail : lib.loading}
        scrollContainerRef={scrollContainerRef}
        activeVideoId={activeVideoId}
        isPlaying={isPlaying}
        isSourcePlaying={playingSourceId === sourceId}
        shuffle={shuffle}
        favoriteIds={favoriteIds}
        onToggleShuffle={onToggleShuffle}
        onTogglePlay={onTogglePlay}
        onPlayTracks={(list, idx) => onPlayTracks(list, idx, sourceId)}
        onQueue={onQueue}
        onFavorite={(t) => void lib.toggleFavorite(t)}
        onAddToPlaylist={onPickPlaylist}
        onRemoveFromPlaylist={
          menampilkanPlaylist
            ? (t) => {
                void lib.removeFromPlaylist(selectedPlaylist.id, t.videoId);
              }
            : undefined
        }
        onEditPlaylist={menampilkanPlaylist ? onEditPlaylist : undefined}
        onRenamePlaylist={menampilkanPlaylist ? onRenamePlaylist : undefined}
        onDeletePlaylist={menampilkanPlaylist ? onDeletePlaylist : undefined}
        onGoSearch={onGoSearch}
        onOpenHistory={!menampilkanPlaylist ? () => setTab("History") : undefined}
      />
    </div>
  );
}

function MobileBackBar({ label, onBack }: { label: string; onBack: () => void }) {
  return (
    <div
      style={{
        display: "flex",
        alignItems: "center",
        justifyContent: "space-between",
        gap: "var(--s-3)",
        paddingBottom: "var(--s-3)",
      }}
    >
      <button
        type="button"
        onClick={onBack}
        className="k-btn k-btn-xs"
        style={{
          minHeight: 36,
          padding: "0 12px",
          fontFamily: "var(--font-mono)",
          letterSpacing: "0.08em",
        }}
      >
        ← KOLEKSI
      </button>
      <span
        className="mono muted"
        style={{
          fontSize: 10.5,
          letterSpacing: "0.08em",
          overflow: "hidden",
          textOverflow: "ellipsis",
          whiteSpace: "nowrap",
        }}
      >
        {label.toUpperCase()}
      </span>
    </div>
  );
}

function MobileKoleksiHub({
  playlists,
  favoriteCount,
  historyCount,
  playingSourceId,
  onOpenFavorites,
  onOpenHistory,
  onOpenPlaylist,
  onOpenMix,
  onGoSearch,
}: {
  playlists: Playlist[];
  favoriteCount: number;
  historyCount: number;
  playingSourceId: number | "favorites" | null;
  onOpenFavorites: () => void;
  onOpenHistory: () => void;
  onOpenPlaylist: (id: number) => void;
  onOpenMix?: () => void;
  onGoSearch: () => void;
}) {
  return (
    <div
      style={{
        padding: "var(--s-4)",
        paddingBottom: 140,
        display: "flex",
        flexDirection: "column",
        gap: "var(--s-4)",
      }}
    >
      {/* Aksi Cepat Koleksi */}
      <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
        <span className="mono" style={{ fontSize: 11, letterSpacing: "0.1em", color: "var(--accent)" }}>
          KOLEKSI TERSIMPAN
        </span>
        {onOpenMix && (
          <button
            type="button"
            onClick={() => {
              triggerHaptic(10);
              onOpenMix();
            }}
            className="k-btn k-btn-accent k-btn-xs"
          >
            ⚡ MIX PLAYLIST
          </button>
        )}
      </div>

      {/* Koleksi Dipin: Lagu Disukai & Riwayat */}
      <div style={{ display: "flex", flexDirection: "column", gap: "var(--s-2)" }}>
        <button
          type="button"
          onClick={onOpenFavorites}
          style={{
            display: "flex",
            alignItems: "center",
            gap: "var(--s-3)",
            padding: "var(--s-2)",
            border:
              playingSourceId === "favorites"
                ? "1px solid var(--accent)"
                : "1px solid var(--line)",
            background: "var(--panel)",
            color: "var(--ink)",
            textAlign: "left",
            cursor: "pointer",
          }}
        >
          <div
            style={{
              width: 56,
              height: 56,
              background: "var(--accent)",
              color: "var(--accent-ink)",
              display: "grid",
              placeItems: "center",
              flex: "0 0 auto",
            }}
          >
            <IkonHati size={24} isi />
          </div>
          <div style={{ minWidth: 0, flex: 1 }}>
            <div style={{ fontFamily: "var(--font-display)", fontSize: 15, fontWeight: 700 }}>
              {T.laguDisukai}
            </div>
            <div className="mono muted" style={{ fontSize: 10.5, marginTop: 2 }}>
              DIPIN · {favoriteCount} LAGU
            </div>
          </div>
          <span className="mono muted" style={{ fontSize: 14, paddingRight: 6 }}>
            ›
          </span>
        </button>

        <button
          type="button"
          onClick={onOpenHistory}
          style={{
            display: "flex",
            alignItems: "center",
            gap: "var(--s-3)",
            padding: "var(--s-2)",
            border: "1px solid var(--line)",
            background: "var(--panel)",
            color: "var(--ink)",
            textAlign: "left",
            cursor: "pointer",
          }}
        >
          <div
            style={{
              width: 56,
              height: 56,
              background: "var(--bg)",
              border: "1px solid var(--line)",
              color: "var(--ink)",
              display: "grid",
              placeItems: "center",
              flex: "0 0 auto",
            }}
          >
            <IkonRiwayat size={22} />
          </div>
          <div style={{ minWidth: 0, flex: 1 }}>
            <div style={{ fontFamily: "var(--font-display)", fontSize: 15, fontWeight: 700 }}>
              {T.riwayatPutar}
            </div>
            <div className="mono muted" style={{ fontSize: 10.5, marginTop: 2 }}>
              {historyCount} LAGU TERAKHIR
            </div>
          </div>
          <span className="mono muted" style={{ fontSize: 14, paddingRight: 6 }}>
            ›
          </span>
        </button>
      </div>

      {/* Daftar Playlist Pengguna */}
      <div style={{ display: "flex", flexDirection: "column", gap: "var(--s-2)" }}>
        <span className="mono muted" style={{ fontSize: 10.5, letterSpacing: "0.1em" }}>
          PLAYLIST KAMU ({playlists.length})
        </span>

        {playlists.length === 0 ? (
          <div
            style={{
              padding: "var(--s-4)",
              border: "1px dashed var(--line)",
              display: "flex",
              flexDirection: "column",
              alignItems: "flex-start",
              gap: "var(--s-2)",
            }}
          >
            <p className="muted" style={{ fontSize: 13 }}>
              Belum ada playlist. Ketuk tab + BUAT di bawah untuk bikin atau impor playlist.
            </p>
            <button type="button" className="k-btn k-btn-accent k-btn-xs" onClick={onGoSearch}>
              CARI LAGU
            </button>
          </div>
        ) : (
          playlists.map((pl) => {
            const aktif = playingSourceId === pl.id;
            return (
              <button
                key={pl.id}
                type="button"
                onClick={() => onOpenPlaylist(pl.id)}
                style={{
                  display: "flex",
                  alignItems: "center",
                  gap: "var(--s-3)",
                  padding: "var(--s-2)",
                  border: aktif ? "1px solid var(--accent)" : "1px solid var(--line)",
                  background: "var(--panel)",
                  color: "var(--ink)",
                  textAlign: "left",
                  cursor: "pointer",
                }}
              >
                <div style={{ flex: "0 0 auto" }}>
                  <PlaylistArt playlist={pl} size={56} />
                </div>
                <div style={{ minWidth: 0, flex: 1 }}>
                  <div
                    style={{
                      fontFamily: "var(--font-display)",
                      fontSize: 15,
                      fontWeight: 700,
                      color: aktif ? "var(--accent)" : "var(--ink)",
                      overflow: "hidden",
                      textOverflow: "ellipsis",
                      whiteSpace: "nowrap",
                    }}
                  >
                    {pl.name}
                  </div>
                  <div
                    className="mono muted"
                    style={{
                      fontSize: 10.5,
                      marginTop: 2,
                      overflow: "hidden",
                      textOverflow: "ellipsis",
                      whiteSpace: "nowrap",
                    }}
                  >
                    {pl.trackCount} LAGU
                    {pl.description ? ` · ${pl.description}` : ""}
                  </div>
                </div>
                <span className="mono muted" style={{ fontSize: 14, paddingRight: 6 }}>
                  ›
                </span>
              </button>
            );
          })
        )}
      </div>
    </div>
  );
}