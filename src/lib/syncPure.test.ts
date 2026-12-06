import { describe, expect, it } from "vitest";
import {
  cocokkanPlaylist,
  cloudLebihBaru,
  fieldPreferensi,
  kelompokPlaylistSenama,
  pilihKeeper,
  pisahkanTombstone,
  prefsBerubah,
  snapshotPreferensi,
  tombstoneMasihBerlaku,
  kunciRiwayat,
  uuidLokal,
  waktuIso,
  type PlaylistCloud,
} from "./syncPure";

const cloud = (
  uuid: string,
  name: string,
  updated = "2026-01-01T00:00:00.000Z",
): PlaylistCloud => ({
  client_uuid: uuid,
  name,
  updated_at: updated,
});

describe("cocokkanPlaylist", () => {
  it("hanya cocok lewat uuid, bukan nama", () => {
    expect(cocokkanPlaylist({ uuid: "u1", name: "Malam" }, cloud("u1", "Malam"))).toBe(true);
    expect(cocokkanPlaylist({ uuid: "u2", name: "Malam" }, cloud("u1", "Malam"))).toBe(false);
    expect(cocokkanPlaylist({ uuid: null, name: "Malam" }, cloud("u1", "Malam"))).toBe(false);
  });

  it("dua playlist senama tidak saling menghapus", () => {
    const lokal = [
      { uuid: "u1", name: "Malam" },
      { uuid: "u2", name: "Malam" },
    ];
    const awan = [cloud("u1", "Malam"), cloud("u2", "Malam")];
    expect(lokal.filter((pl) => awan.some((cp) => cocokkanPlaylist(pl, cp)))).toHaveLength(2);
  });
});

describe("pilihKeeper", () => {
  it("memilih UUID yang masih ada di lokal", () => {
    const group = [cloud("baru", "Malam", "2026-02-01T00:00:00Z"), cloud("lama", "Malam")];
    expect(pilihKeeper(group, new Set(["lama"])).client_uuid).toBe("lama");
  });

  it("jatuh ke updated_at terbaru bila tidak ada UUID lokal", () => {
    const group = [
      cloud("a", "Malam", "2026-01-01T00:00:00Z"),
      cloud("b", "Malam", "2026-03-01T00:00:00Z"),
    ];
    expect(pilihKeeper(group, new Set()).client_uuid).toBe("b");
  });

  it("updated_at seri memilih UUID terkecil, bukan urutan masukan", () => {
    const sama = "2026-02-01T00:00:00.000Z";
    const maju = [cloud("b", "Malam", sama), cloud("a", "Malam", sama)];
    const mundur = [...maju].reverse();
    expect(pilihKeeper(maju, new Set()).client_uuid).toBe("a");
    expect(pilihKeeper(mundur, new Set()).client_uuid).toBe("a");
  });

  it("beberapa UUID lokal juga dipilih secara deterministik", () => {
    const group = [cloud("lokal-b", "Malam"), cloud("lokal-a", "Malam")];
    const lokal = new Set(["lokal-a", "lokal-b"]);
    expect(pilihKeeper(group, lokal).client_uuid).toBe("lokal-a");
    expect(pilihKeeper([...group].reverse(), lokal).client_uuid).toBe("lokal-a");
  });
});

describe("kelompokPlaylistSenama", () => {
  it("mengelompokkan nama case-insensitive dan mengabaikan nama kosong", () => {
    const groups = kelompokPlaylistSenama([
      cloud("a", " Malam "),
      cloud("b", "malam"),
      cloud("c", "Pagi"),
      cloud("d", "   "),
    ]);
    expect(groups).toHaveLength(2);
    expect(groups.find((g) => g.length === 2)?.map((x) => x.client_uuid)).toEqual(["a", "b"]);
  });

  it("menghasilkan daftar UUID lokal yang unik", () => {
    expect([...uuidLokal([{ uuid: "a" }, { uuid: "a" }, { uuid: null }])]).toEqual(["a"]);
  });
});

describe("tombstoneMasihBerlaku", () => {
  const now = Date.parse("2026-03-31T00:00:00Z");
  it("menerima tombstone berumur 30 hari atau kurang", () => {
    expect(tombstoneMasihBerlaku(now - 30 * 24 * 60 * 60 * 1000, now)).toBe(true);
    expect(tombstoneMasihBerlaku(now - 1000, now)).toBe(true);
  });

  it("menolak tombstone lebih tua dari 30 hari dan nilai rusak", () => {
    expect(tombstoneMasihBerlaku(now - 30 * 24 * 60 * 60 * 1000 - 1, now)).toBe(false);
    expect(tombstoneMasihBerlaku(0, now)).toBe(false);
    expect(tombstoneMasihBerlaku(Number.NaN, now)).toBe(false);
  });
});

describe("pisahkanTombstone", () => {
  it("memisahkan baris hidup dan yang sudah dihapus", () => {
    const hasil = pisahkanTombstone([
      { id: 1, deleted_at: null },
      { id: 2, deleted_at: "2026-03-01T00:00:00Z" },
      { id: 3 },
    ]);
    expect(hasil.hidup.map((r) => r.id)).toEqual([1, 3]);
    expect(hasil.terhapus.map((r) => r.id)).toEqual([2]);
  });
});

describe("waktuIso dan cloudLebihBaru", () => {
  it("memakai timestamp lokal dan fallback yang diberikan", () => {
    expect(waktuIso(Date.parse("2026-02-01T00:00:00Z"), "fallback")).toBe(
      "2026-02-01T00:00:00.000Z",
    );
    expect(waktuIso(0, "fallback")).toBe("fallback");
  });

  it("hanya cloud yang lebih baru yang menang", () => {
    const lokal = Date.parse("2026-02-01T00:00:00Z");
    expect(cloudLebihBaru(lokal, "2026-03-01T00:00:00Z")).toBe(true);
    expect(cloudLebihBaru(lokal, "2026-01-01T00:00:00Z")).toBe(false);
    expect(cloudLebihBaru(lokal, null)).toBe(false);
    expect(cloudLebihBaru(lokal, "bukan-tanggal")).toBe(false);
  });
});

describe("preferensi", () => {
  const lokal = { theme: "gelap", accent: "kuning", lang: "id", quality: "high" };

  it("snapshot mendeteksi perubahan setting", () => {
    const snap = snapshotPreferensi(lokal);
    expect(prefsBerubah(lokal, snap)).toBe(false);
    expect(prefsBerubah({ ...lokal, theme: "terang" }, snap)).toBe(true);
  });

  it("snapshot kosong atau rusak dianggap belum tersinkron", () => {
    expect(prefsBerubah(lokal, null)).toBe(false);
    expect(prefsBerubah(lokal, "{rusak")).toBe(true);
  });

  it("field null tidak ikut dikirim ke cloud", () => {
    expect(fieldPreferensi({ theme: "gelap", accent: null, lang: "id", quality: null })).toEqual({
      theme: "gelap",
      lang: "id",
    });
  });
});

describe("kunciRiwayat", () => {
  it("membedakan dua putar lagu yang sama di waktu berbeda", () => {
    expect(kunciRiwayat("abc", 100)).not.toBe(kunciRiwayat("abc", 200));
    expect(kunciRiwayat("abc", 100)).toBe("abc:100");
  });
});
