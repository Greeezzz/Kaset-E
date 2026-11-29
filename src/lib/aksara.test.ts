import { describe, expect, it } from "vitest";
import { adaRomanisasi, punyaAksara, teksBaris } from "./aksara";

describe("punyaAksara", () => {
  it("mengenali Jepang, China, Korea, dan Kirilik", () => {
    expect(punyaAksara("君の名前")).toBe(true);
    expect(punyaAksara("カタカナ")).toBe(true);
    expect(punyaAksara("你好世界")).toBe(true);
    expect(punyaAksara("안녕하세요")).toBe(true);
    expect(punyaAksara("Привет")).toBe(true);
  });

  it("menolak teks latin dan tanda baca", () => {
    expect(punyaAksara("kimi no namae")).toBe(false);
    expect(punyaAksara("— ♪ 123")).toBe(false);
  });
});

describe("adaRomanisasi", () => {
  it("menerima baris beraksara dengan romanisasi berbeda", () => {
    expect(adaRomanisasi({ text: "君の名前", romanized: "kimi no namae" })).toBe(true);
  });

  it("menolak romanisasi kosong", () => {
    expect(adaRomanisasi({ text: "君の名前", romanized: null })).toBe(false);
    expect(adaRomanisasi({ text: "君の名前", romanized: "   " })).toBe(false);
  });

  it("menolak romanisasi yang sama dengan teks asli", () => {
    expect(adaRomanisasi({ text: "君の名前", romanized: "君の名前" })).toBe(false);
  });

  it("menolak baris tanpa aksara", () => {
    expect(adaRomanisasi({ text: "kimi no namae", romanized: "kimi no namae" })).toBe(false);
  });
});

describe("teksBaris", () => {
  const jp = { text: "君の名前", romanized: "kimi no namae" };

  it("menampilkan keduanya saat AKSARA dan LATIN sama-sama aktif", () => {
    expect(teksBaris(jp, { tampilAksara: true, tampilLatin: true })).toEqual({
      asli: "君の名前",
      latin: "kimi no namae",
    });
  });

  it("menyembunyikan aksara asli saat AKSARA dimatikan", () => {
    expect(teksBaris(jp, { tampilAksara: false, tampilLatin: true })).toEqual({
      asli: null,
      latin: "kimi no namae",
    });
  });

  it("menyembunyikan latin saat LATIN dimatikan", () => {
    expect(teksBaris(jp, { tampilAksara: true, tampilLatin: false })).toEqual({
      asli: "君の名前",
      latin: null,
    });
  });

  it("tidak pernah mengosongkan baris: tanpa romanisasi, aksara asli tetap tampil", () => {
    const tanpaLatin = { text: "君の名前", romanized: null };
    expect(teksBaris(tanpaLatin, { tampilAksara: false, tampilLatin: true })).toEqual({
      asli: "君の名前",
      latin: null,
    });
    expect(teksBaris(tanpaLatin, { tampilAksara: false, tampilLatin: false })).toEqual({
      asli: "君の名前",
      latin: null,
    });
  });

  it("memangkas spasi romanisasi", () => {
    expect(
      teksBaris(
        { text: "君の名前", romanized: "  kimi no namae  " },
        {
          tampilAksara: true,
          tampilLatin: true,
        },
      ).latin,
    ).toBe("kimi no namae");
  });
});
