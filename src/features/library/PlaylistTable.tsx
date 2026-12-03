import { useEffect, useRef, useState } from "react";
import type { RefObject } from "react";
import type { Track } from "../../types";
import { CoverArt } from "../../components/CoverArt";
import { formatDuration } from "../../lib/format";
import { T } from "../../lib/strings";
import { IkonPlay, IkonPause, IkonMenu, IkonHati } from "../../components/icons";
import { AksiMenu } from "../../components/AksiMenu";
import { usePrefetchHover } from "../../hooks/usePrefetchHover";
import { TacticalBottomSheet } from "../../components/mobile/TacticalBottomSheet";
import { triggerHaptic } from "../../lib/mobileSensors";

const ROW_HEIGHT = 56;
const OVERSCAN = 6;

interface Props {
  tracks: Track[];
  /** Scroll container induk (`<main>`) untuk menghitung jendela virtualisasi. */
  scrollContainerRef: RefObject<HTMLElement | null>;
  activeVideoId?: string | null;
  isPlaying?: boolean;
  favoriteIds: Set<string>;
  onPlayFromIndex: (index: number) => void;
  onTogglePlay?: () => void;
  onQueue: (track: Track) => void;
  onFavorite: (track: Track) => void;
  onAddToPlaylist: (track: Track) => void;
  /** Ada hanya untuk playlist pengguna (bukan Lagu Disukai / Riwayat). */
  onRemove?: (track: Track) => void;
  labelHapus?: string;
}

export function PlaylistTable({
  tracks,
  scrollContainerRef,
  activeVideoId = null,
  isPlaying = false,
  favoriteIds,
  onPlayFromIndex,
  onTogglePlay,
  onQueue,
  onFavorite,
  onAddToPlaylist,
  onRemove,
  labelHapus,
}: Props) {
  const rootRef = useRef<HTMLDivElement | null>(null);
  const bodyRef = useRef<HTMLDivElement | null>(null);
  const [lebar, setLebar] = useState(900);
  const [range, setRange] = useState({ start: 0, end: Math.min(tracks.length, 30) });
  const [sheetTrack, setSheetTrack] = useState<Track | null>(null);

  useEffect(() => {
    const el = rootRef.current;
    if (!el) return;
    const ukur = () => setLebar(el.clientWidth || 900);
    ukur();
    if (typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(ukur);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  useEffect(() => {
    const scroller = scrollContainerRef.current;
    const hitung = () => {
      if (!scroller || !bodyRef.current) {
        setRange({ start: 0, end: Math.min(tracks.length, 40) });
        return;
      }
      const listTop =
        bodyRef.current.getBoundingClientRect().top -
        scroller.getBoundingClientRect().top +
        scroller.scrollTop;
      const relScroll = Math.max(0, scroller.scrollTop - listTop);
      const viewportH = scroller.clientHeight || 600;
      const barisTerlihat = Math.ceil(viewportH / ROW_HEIGHT) + OVERSCAN;
      const start = Math.min(
        Math.max(0, Math.floor(relScroll / ROW_HEIGHT) - OVERSCAN),
        Math.max(0, tracks.length - barisTerlihat),
      );
      const end = Math.min(tracks.length, start + barisTerlihat + OVERSCAN);
      setRange((prev) => (prev.start === start && prev.end === end ? prev : { start, end }));
    };

    hitung();
    if (!scroller) return;
    scroller.addEventListener("scroll", hitung, { passive: true });
    window.addEventListener("resize", hitung);
    return () => {
      scroller.removeEventListener("scroll", hitung);
      window.removeEventListener("resize", hitung);
    };
  }, [scrollContainerRef, tracks.length]);

  const tracksSebelumnya = useRef(tracks);
  useEffect(() => {
    if (tracksSebelumnya.current === tracks) return;
    tracksSebelumnya.current = tracks;
    const scroller = scrollContainerRef.current;
    if (!scroller || !bodyRef.current) return;
    const listTop =
      bodyRef.current.getBoundingClientRect().top -
      scroller.getBoundingClientRect().top +
      scroller.scrollTop;
    if (scroller.scrollTop > listTop) scroller.scrollTop = listTop;
  }, [tracks, scrollContainerRef]);

  const isCompact = lebar < 520;
  const tampilAlbum = lebar >= 660;
  const gridCols = isCompact
    ? "minmax(0, 1fr) 48px 36px"
    : tampilAlbum
      ? "44px minmax(0, 1fr) minmax(0, 200px) 68px 88px"
      : "44px minmax(0, 1fr) 68px 88px";

  const visibleStart = Math.min(range.start, tracks.length);
  const visibleEnd = Math.min(range.end, tracks.length);
  const topSpace = visibleStart * ROW_HEIGHT;
  const bottomSpace = Math.max(0, (tracks.length - visibleEnd) * ROW_HEIGHT);
  const sheetIsFav = sheetTrack ? favoriteIds.has(sheetTrack.videoId) : false;

  return (
    <>
      <div
        ref={rootRef}
        role="table"
        aria-label={T.playlist}
        style={{ width: "100%", minWidth: 0 }}
      >
        {/* Header kolom */}
        <div
          role="row"
          className="pt-head"
          style={{
            gridTemplateColumns: gridCols,
          }}
        >
          {!isCompact && (
            <span role="columnheader" style={{ textAlign: "center" }}>
              #
            </span>
          )}
          <span role="columnheader">{T.kolomJudul}</span>
          {tampilAlbum && <span role="columnheader">{T.kolomAlbum}</span>}
          <span role="columnheader" style={{ textAlign: "right" }}>
            {T.kolomDurasi}
          </span>
          <span role="columnheader" aria-hidden="true" />
        </div>

        {/* Isi tabel dengan spacer atas & bawah untuk virtualisasi */}
        <div ref={bodyRef} role="rowgroup">
          {topSpace > 0 && <div style={{ height: topSpace }} aria-hidden="true" />}

          {tracks.slice(visibleStart, visibleEnd).map((track, offset) => {
            const index = visibleStart + offset;
            const active = activeVideoId === track.videoId;
            return (
              <BarisTabel
                key={`${track.videoId}-${index}`}
                track={track}
                index={index}
                gridCols={gridCols}
                tampilAlbum={tampilAlbum}
                isCompact={isCompact}
                active={active}
                playing={active && isPlaying}
                favorite={favoriteIds.has(track.videoId)}
                onPlayFromIndex={onPlayFromIndex}
                onTogglePlay={onTogglePlay}
                onQueue={onQueue}
                onFavorite={onFavorite}
                onAddToPlaylist={onAddToPlaylist}
                onRemove={onRemove}
                labelHapus={labelHapus}
                onOpenMobileSheet={(t) => setSheetTrack(t)}
              />
            );
          })}

          {bottomSpace > 0 && <div style={{ height: bottomSpace }} aria-hidden="true" />}
        </div>
      </div>

      {/* Bottom Sheet Aksi Lagu untuk layar mobile/compact */}
      <TacticalBottomSheet
        buka={sheetTrack !== null}
        onTutup={() => setSheetTrack(null)}
        judul={sheetTrack?.title ?? ""}
        subjudul={sheetTrack?.artist ?? ""}
      >
        {sheetTrack && (
          <div style={{ display: "flex", flexDirection: "column", gap: "var(--s-2)" }}>
            <button
              type="button"
              className="k-btn"
              style={{
                width: "100%",
                padding: "13px 12px",
                display: "flex",
                alignItems: "center",
                gap: "var(--s-3)",
                textAlign: "left",
                color: sheetIsFav ? "var(--danger)" : "var(--ink)",
              }}
              onClick={() => {
                triggerHaptic(10);
                const t = sheetTrack;
                setSheetTrack(null);
                onFavorite(t);
              }}
            >
              <IkonHati size={16} isi={sheetIsFav} />
              <span>{sheetIsFav ? T.hapusDariFavorit : T.favoritkan}</span>
            </button>

            <button
              type="button"
              className="k-btn"
              style={{ width: "100%", padding: "13px 12px", textAlign: "left" }}
              onClick={() => {
                triggerHaptic(10);
                const t = sheetTrack;
                setSheetTrack(null);
                onQueue(t);
              }}
            >
              {T.tambahKeAntrean}
            </button>

            <button
              type="button"
              className="k-btn"
              style={{ width: "100%", padding: "13px 12px", textAlign: "left" }}
              onClick={() => {
                triggerHaptic(10);
                const t = sheetTrack;
                setSheetTrack(null);
                onAddToPlaylist(t);
              }}
            >
              {T.tambahKePlaylist}
            </button>

            {onRemove && (
              <button
                type="button"
                className="k-btn"
                style={{
                  width: "100%",
                  padding: "13px 12px",
                  textAlign: "left",
                  color: "var(--danger)",
                  borderColor: "var(--danger)",
                }}
                onClick={() => {
                  triggerHaptic(12);
                  const t = sheetTrack;
                  setSheetTrack(null);
                  onRemove(t);
                }}
              >
                {labelHapus ?? T.hapusDariPlaylist}
              </button>
            )}
          </div>
        )}
      </TacticalBottomSheet>
    </>
  );
}

function BarisTabel({
  track,
  index,
  gridCols,
  tampilAlbum,
  isCompact,
  active,
  playing,
  favorite,
  onPlayFromIndex,
  onTogglePlay,
  onQueue,
  onFavorite,
  onAddToPlaylist,
  onRemove,
  labelHapus,
  onOpenMobileSheet,
}: {
  track: Track;
  index: number;
  gridCols: string;
  tampilAlbum: boolean;
  isCompact: boolean;
  active: boolean;
  playing: boolean;
  favorite: boolean;
  onPlayFromIndex: (index: number) => void;
  onTogglePlay?: () => void;
  onQueue: (track: Track) => void;
  onFavorite: (track: Track) => void;
  onAddToPlaylist: (track: Track) => void;
  onRemove?: (track: Track) => void;
  labelHapus?: string;
  onOpenMobileSheet: (track: Track) => void;
}) {
  const [hover, setHover] = useState(false);
  const hoverPrefetch = usePrefetchHover();
  const [fokus, setFokus] = useState(false);
  const [menuBuka, setMenuBuka] = useState(false);
  const menuRef = useRef<HTMLDivElement | null>(null);

  const tampilAksi = hover || fokus || menuBuka;
  const sorot = active || hover;

  function klikPutar() {
    if (active && playing && onTogglePlay) {
      onTogglePlay();
    } else {
      onPlayFromIndex(index);
    }
  }

  function jalankan(fn: () => void) {
    setMenuBuka(false);
    fn();
  }

  return (
    <div
      role="row"
      onClick={() => {
        if (isCompact) klikPutar();
      }}
      onDoubleClick={() => onPlayFromIndex(index)}
      onMouseEnter={() => {
        setHover(true);
        hoverPrefetch.onHover(track.videoId);
      }}
      onMouseLeave={() => {
        setHover(false);
        hoverPrefetch.onKeluar();
      }}
      onFocus={() => setFokus(true)}
      onBlur={(e) => {
        if (!e.currentTarget.contains(e.relatedTarget as Node)) setFokus(false);
      }}
      className={`pt-row${sorot ? " is-hot" : ""}`}
      style={{
        gridTemplateColumns: gridCols,
        zIndex: menuBuka ? 20 : undefined,
        cursor: isCompact ? "pointer" : undefined,
      }}
    >
      {/* Kolom #: disembunyikan di layar compact agar judul lega */}
      {!isCompact && (
        <div role="cell" style={{ display: "grid", placeItems: "center" }}>
          {tampilAksi ? (
            <button
              type="button"
              onClick={klikPutar}
              aria-label={playing ? `${T.jeda} ${track.title}` : `${T.putar} ${track.title}`}
              style={{
                width: 44,
                height: 44,
                display: "grid",
                placeItems: "center",
                color: "var(--ink)",
                fontSize: 13,
              }}
            >
              {playing ? <IkonPause size={13} /> : <IkonPlay size={13} />}
            </button>
          ) : playing ? (
            <span className="eq-bars" style={{ color: "var(--ink)" }} aria-label={T.sedangDiputar}>
              <span />
              <span />
              <span />
            </span>
          ) : (
            <span className="pt-num">{String(index + 1).padStart(2, "0")}</span>
          )}
        </div>
      )}

      {/* Kolom JUDUL: cover 40x40 + judul + artis */}
      <div
        role="cell"
        style={{ display: "flex", alignItems: "center", gap: "var(--s-3)", minWidth: 0 }}
      >
        <CoverArt coverKey={track.coverKey} title={track.title} size={40} radius={0} />
        <div style={{ minWidth: 0, flex: 1 }}>
          <div className={`pt-title${active ? " is-active" : ""}`}>{track.title}</div>
          <div className="pt-artist">{track.artist}</div>
        </div>
      </div>

      {/* Kolom ALBUM */}
      {tampilAlbum && (
        <div role="cell" className="pt-album">
          {track.album ?? "—"}
        </div>
      )}

      {/* Kolom DURASI */}
      <div role="cell" className="pt-dur">
        {formatDuration(track.durationMs)}
      </div>

      {/* Kolom AKSI */}
      <div
        role="cell"
        className="pt-actions"
        onClick={(e) => e.stopPropagation()}
        style={{
          opacity: tampilAksi || isCompact ? 1 : 0,
          pointerEvents: tampilAksi || isCompact ? "auto" : "none",
          transition: "opacity var(--t-fast) var(--ease)",
        }}
      >
        {!isCompact && (
          <button
            type="button"
            onClick={() => onFavorite(track)}
            aria-label={favorite ? T.hapusDariFavorit : T.favoritkan}
            aria-pressed={favorite}
            title={favorite ? T.hapusDariFavorit : T.favoritkan}
            className="pt-act-btn"
          >
            <IkonHati size={15} isi={favorite} />
          </button>
        )}

        <div ref={menuRef} style={{ position: "relative" }}>
          <button
            type="button"
            onClick={() => {
              if (isCompact) {
                triggerHaptic(10);
                onOpenMobileSheet(track);
              } else {
                setMenuBuka((b) => !b);
              }
            }}
            aria-label={T.aksiLain}
            aria-haspopup="menu"
            aria-expanded={!isCompact ? menuBuka : undefined}
            title={T.aksiLain}
            className="pt-act-btn"
          >
            <IkonMenu size={16} />
          </button>

          {!isCompact && menuBuka && (
            <AksiMenu
              anchor={menuRef.current}
              onClose={() => setMenuBuka(false)}
              aksi={[
                {
                  label: T.tambahKeAntrean,
                  onClick: () => jalankan(() => onQueue(track)),
                },
                {
                  label: T.tambahKePlaylist,
                  onClick: () => jalankan(() => onAddToPlaylist(track)),
                },
                ...(onRemove
                  ? [
                      {
                        label: labelHapus ?? T.hapusDariPlaylist,
                        onClick: () => jalankan(() => onRemove(track)),
                        bahaya: true,
                      },
                    ]
                  : []),
              ]}
            />
          )}
        </div>
      </div>
    </div>
  );
}
