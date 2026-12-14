"use client";

import { useSyncExternalStore } from "react";
import type { Aset, Rilis } from "@/lib/github";
import { RELEASES_URL, VERSI } from "@/lib/site";

type Perangkat = "windows" | "android" | "lain";

const diam = () => () => {};
const bacaPerangkat = (): Perangkat =>
  /Android/i.test(navigator.userAgent)
    ? "android"
    : /Windows NT/i.test(navigator.userAgent)
      ? "windows"
      : "lain";
/** Peramban bawaan Instagram/Facebook sering gagal mengunduh berkas. */
const bacaInApp = () => /Instagram|FBAN|FBAV|Line\//i.test(navigator.userAgent);

function usePerangkat() {
  return useSyncExternalStore(diam, bacaPerangkat, () => "lain" as const);
}

/** Tombol utama di hero: langsung ke berkas yang cocok dengan perangkat. */
export function HeroDownload({ rilis }: { readonly rilis: Rilis }) {
  const perangkat = usePerangkat();
  const aset = perangkat === "windows" ? rilis.exe : perangkat === "android" ? rilis.apk : null;
  const label =
    perangkat === "windows"
      ? "Unduh untuk Windows"
      : perangkat === "android"
        ? "Unduh APK Android"
        : "Unduh Kaset";
  return (
    <a href={aset?.url ?? "#unduh"} className="btn btn-primary btn-lg">
      {label} <span aria-hidden="true">↓</span>
    </a>
  );
}

interface Kartu {
  readonly id: string;
  readonly os: Perangkat;
  readonly judul: string;
  readonly format: string;
  readonly aset: Aset | null;
  readonly syarat: string;
  readonly catatan: string;
}

export function DownloadCards({ rilis }: { readonly rilis: Rilis }) {
  const perangkat = usePerangkat();
  const inApp = useSyncExternalStore(diam, bacaInApp, () => false);

  const kartu: Kartu[] = [
    {
      id: "exe",
      os: "windows",
      judul: "Windows Installer",
      format: ".EXE",
      aset: rilis.exe,
      syarat: "Windows 10/11 · x64",
      catatan:
        "Dipasang per pengguna, tanpa izin Administrator. Kalau SmartScreen muncul: More info → Run anyway (aplikasinya belum pakai sertifikat code-signing).",
    },
    {
      id: "apk",
      os: "android",
      judul: "Android APK",
      format: ".APK",
      aset: rilis.apk,
      syarat: "Android 8.0+ · arm64-v8a",
      catatan:
        "Buka berkasnya, lalu izinkan “Instal aplikasi tidak dikenal” untuk peramban atau file manager yang kamu pakai.",
    },
    {
      id: "zip",
      os: "windows",
      judul: "Windows Portable",
      format: ".ZIP",
      aset: rilis.zip,
      syarat: "Windows 10/11 · x64",
      catatan: "Tanpa pemasangan: ekstrak ke folder mana saja, lalu jalankan kaset-desktop.exe.",
    },
  ];

  const urut =
    perangkat === "android" ? ["apk", "exe", "zip"] : ["exe", "apk", "zip"];

  return (
    <>
      {inApp ? (
        <p className="callout" role="note">
          Kamu sedang di peramban bawaan aplikasi. Kalau unduhan tidak jalan, ketuk menu{" "}
          <b>⋮</b> lalu pilih <b>Buka di browser</b> (Chrome atau Safari).
        </p>
      ) : null}
      {perangkat === "lain" ? (
        <p className="note">
          Kaset tersedia untuk Windows dan Android. Belum ada versi iPhone, macOS, atau Linux siap
          pakai.
        </p>
      ) : null}

      <ul className="downloads">
        {urut.map((id) => {
          const k = kartu.find((x) => x.id === id)!;
          const utama = k.os === perangkat && k.id !== "zip";
          return (
            <li key={k.id} className={`panel${utama ? " panel-hot" : ""}`}>
              <p className="mono muted">
                {k.format} · {k.syarat}
              </p>
              <h3>{k.judul}</h3>
              {utama ? <span className="tag tag-hot mono">Cocok untuk perangkatmu</span> : null}
              <p className="body">{k.catatan}</p>
              <a
                className={`btn ${utama || (perangkat === "lain" && k.id !== "zip") ? "btn-primary" : "btn-ghost"}`}
                href={k.aset?.url ?? rilis.halaman}
                rel="noopener"
              >
                {k.aset ? `Unduh ${k.format} · ${k.aset.ukuran}` : "Buka halaman rilis"}
              </a>
            </li>
          );
        })}
      </ul>

      <p className="note mono">
        {rilis.tag
          ? `Berkas dari rilis GitHub terbaru: ${rilis.tag}${rilis.tag === `v${VERSI}` ? "" : ` (halaman ini menjelaskan v${VERSI})`}`
          : "Daftar berkas belum bisa dibaca dari GitHub; tombol membuka halaman rilis."}{" "}
        · <a href={RELEASES_URL}>Semua rilis & SHA256SUMS.txt</a>
      </p>
    </>
  );
}
