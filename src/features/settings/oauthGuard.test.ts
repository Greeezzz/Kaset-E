import { describe, expect, it } from "vitest";
import {
  galatDariCallback,
  kodeDariCallback,
  kodeDariPayload,
  sesiManualDariInput,
  urlCallbackSah,
} from "../../lib/oauthGuard";

describe("urlCallbackSah", () => {
  it("menerima deep link callback yang benar", () => {
    expect(urlCallbackSah("kaset://auth/callback?code=x")).toBe(true);
    expect(urlCallbackSah("kaset://auth/callback#code=x")).toBe(true);
    expect(urlCallbackSah("kaset://auth/callback")).toBe(true);
  });

  it("menolak host atau path lain", () => {
    expect(urlCallbackSah("kaset://evil#access_token=x")).toBe(false);
    expect(urlCallbackSah("kaset://auth/callback.evil.com?code=x")).toBe(false);
    expect(urlCallbackSah("kaset://auth/other?code=x")).toBe(false);
    expect(urlCallbackSah("kaset://auth/callback/../evil?code=x")).toBe(false);
  });

  it("menolak skema selain kaset", () => {
    expect(urlCallbackSah("https://evil.example/#access_token=x")).toBe(false);
    expect(urlCallbackSah("http://127.0.0.1:3000/#access_token=x")).toBe(false);
  });
});

describe("kodeDariCallback", () => {
  it("mengambil code dari query", () => {
    expect(kodeDariCallback("kaset://auth/callback?code=abc123")).toBe("abc123");
  });

  it("menolak payload token mentah", () => {
    expect(kodeDariCallback("kaset://evil#access_token=x")).toBeNull();
    expect(kodeDariCallback("kaset://auth/callback#access_token=x&refresh_token=y")).toBeNull();
    expect(kodeDariCallback("kaset://auth/callback")).toBeNull();
    expect(kodeDariCallback("kaset://auth/callback?code=")).toBeNull();
  });
});

describe("kodeDariPayload", () => {
  it("menerima code dari loopback server desktop (potongan query)", () => {
    expect(kodeDariPayload("code=abc123")).toBe("abc123");
    expect(kodeDariPayload("?code=abc123&state=xyz")).toBe("abc123");
    expect(kodeDariPayload("#code=abc123")).toBe("abc123");
  });

  it("menerima deep link yang sah", () => {
    expect(kodeDariPayload("kaset://auth/callback?code=abc123")).toBe("abc123");
  });

  it("menolak payload bertoken mentah dari jalur luar", () => {
    expect(kodeDariPayload("access_token=x&refresh_token=y")).toBeNull();
    expect(kodeDariPayload("kaset://auth/callback#access_token=x&refresh_token=y")).toBeNull();
    expect(kodeDariPayload("kaset://evil?code=x")).toBeNull();
    expect(kodeDariPayload("https://evil.example/?code=x")).toBeNull();
    expect(kodeDariPayload("")).toBeNull();
  });
});

describe("galatDariCallback", () => {
  it("membaca error_description", () => {
    expect(galatDariCallback("kaset://auth/callback?error=access_denied")).toBe("access_denied");
    expect(
      galatDariCallback("kaset://auth/callback#error=server_error&error_description=Gagal"),
    ).toBe("Gagal");
  });
});

describe("sesiManualDariInput", () => {
  it("mengizinkan token mentah hanya untuk input manual", () => {
    expect(sesiManualDariInput("#access_token=a&refresh_token=b")).toEqual({
      accessToken: "a",
      refreshToken: "b",
    });
    expect(
      sesiManualDariInput("http://localhost:3000/#access_token=xyz&refresh_token=abc"),
    ).toEqual({ accessToken: "xyz", refreshToken: "abc" });
  });

  it("mengembalikan null kalau tidak ada token", () => {
    expect(sesiManualDariInput("kaset://auth/callback?code=abc")).toEqual({
      accessToken: null,
      refreshToken: null,
    });
  });
});
