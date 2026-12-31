import type { Metadata } from "next";
import Link from "next/link";
import { decodeMixtapeCode } from "@/lib/mixtape";
import { MixtapeClient } from "./MixtapeClient";

export const dynamic = "force-dynamic";

export async function generateMetadata({
  params,
}: {
  params: Promise<{ code: string }>;
}): Promise<Metadata> {
  const { code } = await params;
  const card = decodeMixtapeCode(code);
  if (!card) {
    return { title: "Mixtape tidak valid" };
  }
  const fromPart = card.from ? ` dari ${card.from}` : "";
  const desc = card.note
    ? `"${card.note}" — ${card.tracks.length} lagu (Side A/B) · Mixtape C-60 Kaset`
    : `${card.tracks.length} lagu pilihan${fromPart} di Mixtape C-60 Kaset.`;
  const ogUrl = `/m/${encodeURIComponent(code)}/opengraph-image`;
  const titleText = `${card.title}${fromPart} — Mixtape C-60`;

  return {
    title: titleText,
    description: desc,
    openGraph: {
      title: titleText,
      description: desc,
      url: `/m/${encodeURIComponent(code)}`,
      type: "music.playlist",
      images: [
        {
          url: ogUrl,
          width: 1200,
          height: 630,
          alt: `Mixtape C-60 ${card.title}`,
        },
      ],
    },
    twitter: {
      card: "summary_large_image",
      title: titleText,
      description: desc,
      images: [ogUrl],
    },
  };
}

export default async function MixtapePage({
  params,
}: {
  params: Promise<{ code: string }>;
}) {
  const { code } = await params;
  const card = decodeMixtapeCode(code);
  if (!card) {
    return (
      <div
        data-nav-band="night"
        className="min-h-screen bg-[#0C0D12] px-4 pt-28 pb-20 text-[#F4F5F8]"
      >
        <div className="mx-auto max-w-[520px] rounded-[20px] bg-[#14161C] p-8 text-center">
          <div className="mx-auto mb-4 flex h-12 w-12 items-center justify-center rounded-2xl bg-[#F2C900] text-lg font-extrabold text-[#121317]">
            K
          </div>
          <h1 className="text-2xl font-bold text-[#F4F5F8]">
            Kode Pita Tidak Valid
          </h1>
          <p className="mt-2 text-sm text-[#9DA4B4]">
            Tautan Mixtape C-60 ini rusak atau terpotong. Minta pengirim
            menyalin ulang tautan dari tombol Kirim Kaset.
          </p>
          <div className="mt-6">
            <Link
              href="/"
              className="inline-flex h-11 items-center justify-center rounded-full bg-[#F2C900] px-5 text-sm font-semibold text-[#121317]"
            >
              Kembali ke Kaset
            </Link>
          </div>
        </div>
      </div>
    );
  }
  return <MixtapeClient card={card} code={code} />;
}
