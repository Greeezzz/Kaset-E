"use client";

import Link from "next/link";
import { useRouter } from "next/navigation";
import { useState, type FormEvent } from "react";
import { extractMixtapeCode } from "@/lib/mixtape";

export default function MixtapeLandingPage() {
  const router = useRouter();
  const [input, setInput] = useState("");
  const [error, setError] = useState<string | null>(null);

  function handleOpen(e: FormEvent) {
    e.preventDefault();
    const code = extractMixtapeCode(input);
    if (!code) {
      setError(
        "Kode pita tidak dikenali. Tempel link /m/k1_... atau kode k1_... dari tombol Kirim Kaset.",
      );
      return;
    }
    setError(null);
    router.push(`/m/${encodeURIComponent(code)}`);
  }

  return (
    <div
      data-nav-band="night"
      className="min-h-screen bg-[#0C0D12] bg-[radial-gradient(circle_at_top_center,rgba(242,201,0,0.10),transparent_44%)] px-4 pt-28 pb-20 text-[#F4F5F8]"
    >
      <main className="mx-auto max-w-[560px] rounded-[24px] border border-white/10 bg-[#14161C] p-6 shadow-2xl sm:p-8">
        <div className="flex items-center gap-2.5">
          <span className="inline-flex h-8 w-8 items-center justify-center rounded-lg bg-[#F2C900] text-sm font-extrabold text-[#121317]">
            K
          </span>
          <span className="font-mono text-xs font-semibold tracking-widest text-[#F2C900] uppercase">
            KIRIM KASET · MIXTAPE C-60
          </span>
        </div>

        <h1 className="mt-4 text-2xl font-extrabold tracking-tight text-[#F4F5F8] sm:text-3xl">
          Buka Pita Mixtape Temanmu
        </h1>
        <p className="mt-2 text-sm leading-relaxed text-[#9DA4B4]">
          Tempel tautan playlist atau kode pita{" "}
          <code className="rounded bg-white/8 px-1.5 py-0.5 font-mono text-xs text-[#F4F5F8]">
            k1_…
          </code>{" "}
          yang dibagikan lewat tombol <strong>Kirim Kaset</strong> di aplikasi
          Kaset.
        </p>

        <form onSubmit={handleOpen} className="mt-5 flex flex-col gap-3">
          <input
            type="text"
            value={input}
            onChange={(e) => {
              setInput(e.target.value);
              if (error) setError(null);
            }}
            placeholder="https://kaset.cheloarchive.my.id/m/k1_... atau k1_..."
            className="h-12 w-full rounded-[14px] border border-white/12 bg-[#0C0D12] px-4 font-mono text-xs text-[#F4F5F8] placeholder:text-[#6B7280] focus:border-[#F2C900] focus:outline-none"
          />
          {error ? (
            <p className="text-xs font-medium text-[#FCA5A5]">{error}</p>
          ) : null}
          <button
            type="submit"
            className="inline-flex h-11 cursor-pointer items-center justify-center rounded-full bg-[#F2C900] px-6 text-sm font-bold text-[#121317] transition hover:opacity-90"
          >
            Putar &amp; Lihat Kaset
          </button>
        </form>

        <div className="mt-6 flex items-center justify-between border-t border-white/8 pt-4 text-xs text-[#8B92A3]">
          <Link href="/" className="transition hover:text-[#F4F5F8]">
            ← Kembali ke Beranda
          </Link>
          <a
            href="https://github.com/Greeezzz/Kaset-E/releases/latest"
            target="_blank"
            rel="noreferrer"
            className="transition hover:text-[#F2C900]"
          >
            Unduh Kaset Desktop / Android
          </a>
        </div>
      </main>
    </div>
  );
}
