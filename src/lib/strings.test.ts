import { afterEach, describe, expect, it } from "vitest";
import { EN_STRINGS, ID_STRINGS, T, getAppLanguage, setAppLanguage } from "./strings";

afterEach(() => {
  setAppLanguage("en");
});

describe("kamus strings", () => {
  it("memiliki kunci yang sama di kedua bahasa", () => {
    expect(Object.keys(ID_STRINGS).sort()).toEqual(Object.keys(EN_STRINGS).sort());
  });

  it("tidak meninggalkan nilai kosong", () => {
    for (const dict of [ID_STRINGS, EN_STRINGS]) {
      for (const [kunci, nilai] of Object.entries(dict)) {
        if (typeof nilai === "string") expect(nilai.trim(), kunci).not.toBe("");
      }
    }
  });

  it("T mengikuti bahasa yang aktif", () => {
    setAppLanguage("en");
    expect(getAppLanguage()).toBe("en");
    expect(T.navCari).toBe("SEARCH");

    setAppLanguage("id");
    expect(getAppLanguage()).toBe("id");
    expect(T.navCari).toBe("CARI");
  });
});
