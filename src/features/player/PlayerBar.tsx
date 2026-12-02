import type { PlayerState } from "../../types";
import { CoverArt } from "../../components/CoverArt";
import { SeekBar } from "./SeekBar";
import { VolumeControl } from "./VolumeControl";
import { T } from "../../lib/strings";
import {
  IkonAcak,
  IkonAcakPintar,
  IkonExpandDiagonal,
  IkonHati,
  IkonKaset,
  IkonLirikMic,
  IkonNext,
  IkonPause,
  IkonPlay,
  IkonPrev,
  IkonQueueLayers,
  IkonRepeat,
} from "../../components/icons";

/**
 * Player bar tiga zona ("control deck", DESIGN-LAYOUT §6, DESIGN-ENDFIELD §6).
 *
 * Hirarki:
 * - Zona kiri: cover 56px + identitas lagu.
 * - Zona tengah: transport controls + seek bar.
 * - Zona kanan: Deretan aksi ikon SVG (Kaset, Mic/Lirik, Queue/Layers, Divider, Volume, Fullscreen/Expand).
 */
export function PlayerBar({
  state,
  onToggle,
  onNext,
  onPrevious,
  onSeek,
  onVolume,
  onToggleKaset,
  onToggleLyrics,
  onToggleQueue,
  onOpenFullscreen,
  onToggleFavorite,
  onToggleShuffle,
  onCycleRepeat,
  isFavorite = false,
  shuffle = false,
  shufflePintar = false,
  repeat = "off",
  kasetActive = false,
  lyricsActive = false,
  queueOpen = false,
}: {
  state: PlayerState;
  onToggle: () => void;
  onNext?: () => void;
  onPrevious?: () => void;
  onSeek?: (positionMs: number) => void;
  onVolume?: (volume: number) => void;
  onToggleKaset?: () => void;
  onToggleLyrics?: () => void;
  onToggleQueue?: () => void;
  onOpenFullscreen?: () => void;
  onToggleFavorite?: () => void;
  onToggleShuffle?: () => void;
  onCycleRepeat?: () => void;
  isFavorite?: boolean;
  shuffle?: boolean;
  shufflePintar?: boolean;
  repeat?: "off" | "all" | "one";
  kasetActive?: boolean;
  lyricsActive?: boolean;
  queueOpen?: boolean;
}) {
  const playing = state.status === "playing";
  const loading = state.status === "loading";
  const failed = state.status === "error";
  const ada = Boolean(state.track);
  const labelRepeat = repeat === "one" ? T.repeatOne : repeat === "all" ? T.repeatAll : T.repeatOff;

  return (
    <footer
      aria-label="Kontrol pemutar"
      style={{
        height: "var(--playerbar-h)",
        flex: "0 0 var(--playerbar-h)",
        // Garis atas tegas: playerbar adalah dek kontrol, bukan panel biasa.
        borderTop: "1px solid var(--line-strong)",
        background: "var(--panel)",
        display: "grid",
        gridTemplateColumns: "minmax(0, 1fr) minmax(320px, 2.2fr) minmax(0, 1.25fr)",
        alignItems: "center",
        gap: "var(--s-4)",
        padding: "0 var(--s-4)",
        overflow: "hidden",
      }}
    >
      {/* Zona kiri: cover 56px dengan corner brackets + identitas lagu. */}
      <div
        style={{
          display: "flex",
          alignItems: "center",
          gap: "var(--s-3)",
          minWidth: 0,
          textAlign: "left",
          padding: 0,
        }}
      >
        <span className="bracketed pb-cover">
          {ada ? (
            <CoverArt
              coverKey={state.track!.coverKey}
              title={state.track!.title}
              size={56}
              radius={0}
            />
          ) : (
            <span
              style={{
                width: 56,
                height: 56,
                display: "block",
                background: "var(--panel-2)",
              }}
              aria-hidden="true"
            />
          )}
        </span>

        <div className="pb-identity" style={{ flex: 1 }}>
          <div className="pb-title">{state.track?.title ?? T.belumAdaLagu}</div>
          <div className="pb-artist">
            {failed ? T.audioGagalPutar : (state.track?.artist ?? "\u2014")}
          </div>
        </div>

        {onToggleFavorite && (
          <button
            type="button"
            onClick={onToggleFavorite}
            disabled={!ada}
            aria-label={isFavorite ? T.hapusDariFavorit : T.favoritkan}
            aria-pressed={isFavorite}
            title={isFavorite ? T.hapusDariFavorit : T.favoritkan}
            style={{
              width: 36,
              height: 36,
              minWidth: 36,
              display: "grid",
              placeItems: "center",
              flex: "0 0 auto",
              color: isFavorite ? "var(--accent-fg)" : "var(--ink-muted)",
              opacity: ada ? 1 : 0.4,
              cursor: ada ? "pointer" : "not-allowed",
            }}
          >
            <IkonHati size={17} isi={isFavorite} />
          </button>
        )}
      </div>

      {/* Zona tengah: kontrol transport + seek bar. */}
      <div
        style={{
          display: "flex",
          flexDirection: "column",
          alignItems: "center",
          gap: "var(--s-1)",
          minWidth: 0,
        }}
      >
        <div style={{ display: "flex", alignItems: "center", gap: "var(--s-2)" }}>
          {onToggleShuffle && (
            <TombolAksiIkon
              label={shufflePintar ? T.acakPintar : T.acak}
              aktif={shuffle}
              onClick={onToggleShuffle}
              title={shuffle && shufflePintar ? T.acakPintarHint : T.acak}
            >
              {shuffle && shufflePintar ? <IkonAcakPintar size={16} /> : <IkonAcak size={16} />}
            </TombolAksiIkon>
          )}

          <TombolIkon label={T.laguSebelumnya} onClick={onPrevious} disabled={!ada || !onPrevious}>
            <IkonPrev size={16} />
          </TombolIkon>

          <button
            type="button"
            onClick={onToggle}
            disabled={!ada}
            aria-label={playing ? T.jeda : T.putar}
            title={playing ? T.jeda : T.putar}
            className="pb-play"
          >
            {loading ? (
              <span aria-hidden="true" style={{ fontSize: 18, letterSpacing: 1 }}>
                {"\u2026"}
              </span>
            ) : playing ? (
              <IkonPause size={20} />
            ) : (
              <IkonPlay size={20} />
            )}
          </button>

          <TombolIkon label={T.laguBerikutnya} onClick={onNext} disabled={!ada || !onNext}>
            <IkonNext size={16} />
          </TombolIkon>

          {onCycleRepeat && (
            <TombolAksiIkon
              label={labelRepeat}
              aktif={repeat !== "off"}
              onClick={onCycleRepeat}
              title={labelRepeat}
            >
              <IkonRepeat size={16} satu={repeat === "one"} />
            </TombolAksiIkon>
          )}
        </div>

        <SeekBar
          positionMs={state.positionMs}
          durationMs={state.durationMs}
          onSeek={(ms) => onSeek?.(ms)}
          disabled={!ada || !onSeek}
          loading={loading}
        />
      </div>

      {/* Zona kanan: Icon-Only SVG Controls (Kaset, Mic, Queue, Divider, Volume, Expand) */}
      <div
        style={{
          display: "flex",
          justifyContent: "flex-end",
          alignItems: "center",
          gap: 6,
          minWidth: 0,
        }}
      >
        {/* 1. Mode Kaset */}
        {onToggleKaset && (
          <TombolAksiIkon
            label={T.labelModeKaset}
            aktif={kasetActive}
            onClick={onToggleKaset}
            title={T.tipModeKaset}
          >
            <IkonKaset size={18} />
          </TombolAksiIkon>
        )}

        {/* 2. Lirik (Mic) */}
        {onToggleLyrics && (
          <TombolAksiIkon
            label={T.labelLirikLagu}
            aktif={lyricsActive}
            onClick={onToggleLyrics}
            title={T.tipLirik}
          >
            <IkonLirikMic size={18} />
          </TombolAksiIkon>
        )}

        {/* 3. Panel Kanan (Queue/Layers) */}
        {onToggleQueue && (
          <TombolAksiIkon
            label={T.labelPanelKanan}
            aktif={queueOpen}
            onClick={onToggleQueue}
            title={T.tipPanelKanan}
          >
            <IkonQueueLayers size={18} />
          </TombolAksiIkon>
        )}

        {/* Divider Vertikal */}
        <div className="pb-divider" aria-hidden="true" />

        {/* Volume */}
        {onVolume ? (
          <VolumeControl volume={state.volume} onChange={onVolume} />
        ) : (
          <span className="pb-volume-readout">{Math.round(state.volume * 100)}%</span>
        )}

        {/* 4. Fullscreen / Expand */}
        {onOpenFullscreen && (
          <TombolAksiIkon
            label={T.layarPenuh}
            aktif={false}
            onClick={onOpenFullscreen}
            title={T.layarPenuh}
          >
            <IkonExpandDiagonal size={18} />
          </TombolAksiIkon>
        )}
      </div>
    </footer>
  );
}

/**
 * Tombol aksi ikon SVG kanan bawah dengan status aktif kuning Endfield.
 */
function TombolAksiIkon({
  children,
  label,
  title,
  aktif = false,
  onClick,
  disabled = false,
}: {
  children: React.ReactNode;
  label: string;
  title?: string;
  aktif?: boolean;
  onClick?: () => void;
  disabled?: boolean;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      disabled={disabled}
      aria-label={label}
      aria-pressed={aktif}
      title={title ?? label}
      className="icon-btn"
    >
      {children}
    </button>
  );
}

/**
 * Tombol ikon tanpa latar (area sentuh 44x44px).
 */
function TombolIkon({
  children,
  label,
  onClick,
  disabled,
}: {
  children: React.ReactNode;
  label: string;
  onClick?: () => void;
  disabled?: boolean;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      disabled={disabled}
      aria-label={label}
      title={label}
      className="icon-btn"
      style={{ width: 44, height: 44, minWidth: 44, color: "var(--ink)" }}
    >
      {children}
    </button>
  );
}
