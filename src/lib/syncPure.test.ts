import { describe, expect, it } from "vitest";
import {
  cocokkanPlaylist,
  kelompokPlaylistSenama,
  pilihKeeper,
  uuidLokal,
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
