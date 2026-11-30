import type { MockTrack } from "@/types/kaset";

/**
 * Katalog contoh untuk simulator Control Deck.
 * Semua judul, artis, dan album fiktif dan orisinal — tidak ada sampul atau
 * nama lagu pihak ketiga, sesuai guardrail legal 01-ART-DIRECTION §6.
 */
export const MOCK_TRACKS: readonly MockTrack[] = [
  {
    id: "trk-001",
    index: "01",
    title: "Concrete Bloom",
    artist: "Halcyon Slate",
    album: "Third Shift",
    durationSec: 214,
    bpm: 92,
    coverSeed: "concrete-bloom",
    isRecommended: true,
  },
  {
    id: "trk-002",
    index: "02",
    title: "Copper Rain",
    artist: "Mira Vael",
    album: "Ferrous",
    durationSec: 248,
    bpm: 118,
    coverSeed: "copper-rain",
  },
  {
    id: "trk-003",
    index: "03",
    title: "Night Ferry Frequency",
    artist: "Kanto Signal",
    album: "Low Tide Transmissions",
    durationSec: 301,
    bpm: 84,
    coverSeed: "night-ferry",
  },
  {
    id: "trk-004",
    index: "04",
    title: "Tape Hiss Cathedral",
    artist: "Ordinance",
    album: "Room Tone",
    durationSec: 195,
    bpm: 76,
    coverSeed: "tape-hiss",
  },
  {
    id: "trk-005",
    index: "05",
    title: "Static Procession",
    artist: "Halcyon Slate",
    album: "Third Shift",
    durationSec: 262,
    bpm: 104,
    coverSeed: "static-procession",
    isRecommended: true,
  },
  {
    id: "trk-006",
    index: "06",
    title: "Blue Hour Ledger",
    artist: "Sable Index",
    album: "Ledger",
    durationSec: 233,
    bpm: 96,
    coverSeed: "blue-hour-ledger",
  },
];
