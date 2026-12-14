import type { ReactNode } from "react";
import { CassetteDeck } from "@/components/CassetteDeck";
import { DownloadCards, HeroDownload } from "@/components/Download";
import { Model3D } from "@/components/Model3D";
import { Showcase } from "@/components/Showcase";
import { Team } from "@/components/Team";
import { ThemeToggle } from "@/components/ThemeToggle";
import { ambilRilis } from "@/lib/github";
import { fetchCoreOperators } from "@/lib/githubOperators";
import { REPO_URL, SITE_URL, VERSI } from "@/lib/site";

export const revalidate = 1800;

function Seksi({
  id,
  no,
  label,
  judul,
  pengantar,
  children,
}: {
  readonly id: string;
  readonly no: string;
  readonly label: string;
  readonly judul: string;
  readonly pengantar?: string;
  readonly children: ReactNode;
}) {
  return (
    <section id={id} className="section" aria-labelledby={`${id}-judul`}>
      <div className="wrap">
        <p className="section-head mono">
          <b>{no}</b> {label}
        </p>
        <h2 id={`${id}-judul`}>{judul}</h2>
        {pengantar ? <p className="lead">{pengantar}</p> : null}
        {children}
      </div>
    </section>
  );
}

function Daftar({ isi }: { readonly isi: readonly (readonly [string, string, string])[] }) {
  return (
    <ul className="cards">
      {isi.map(([spek, judul, teks]) => (
        <li key={judul} className="panel">
          <p className="spec mono">{spek}</p>
          <h3>{judul}</h3>
          <p className="body">{teks}</p>
        </li>
      ))}
    </ul>
  );
}

const AUDIO = [
  ["10 BAND", "Equalizer biquad", "Atur sendiri sepuluh pita frekuensi, atau pakai preset Tape Warmth untuk karakter hangat khas pita."],
  ["-14 LUFS", "Normalisasi otomatis", "Volume antarlagu diratakan ke target -14 LUFS, jadi kamu tidak perlu bolak-balik mengatur volume."],
  ["1–12 DTK", "Gapless & Crossfade", "Gapless menyambung tanpa jeda saat lagu berikutnya sudah siap. Crossfade bisa kamu atur 1 sampai 12 detik; di Android berupa fade berurutan."],
  ["OPSIONAL", "Deck SFX", "Bunyi mekanik tombol kaset saat kamu menekan kontrol. Mati dari awal, nyalakan kalau suka."],
] as const;

const DESKTOP = [
  ["CTRL + M", "Compact Mini-Player", "Jendela kecil yang bisa kamu setel selalu di atas, buat ditemani kerja atau nge-game."],
  ["SMTC", "Kontrol media Windows", "Tombol media keyboard dan panel media Windows langsung mengendalikan Kaset."],
  ["CTRL + K", "Pencarian cepat", "Loncat ke kolom cari dari mana saja, lalu putar tanpa pindah halaman."],
] as const;

const PINTASAN = [
  ["Spasi", "Putar / jeda"],
  ["← →", "Geser 5 detik"],
  ["↑ ↓", "Volume"],
  ["M", "Bisukan"],
  ["S", "Acak"],
  ["R", "Ulangi"],
  ["L", "Lirik"],
  ["Q", "Antrean"],
] as const;

const PUSTAKA = [
  ["KATALOG", "YouTube Music", "Cari lagu dan video, dengan cadangan pencarian YouTube biasa supaya rilisan indie tetap ketemu."],
  ["LIKED SYNC", "Lagu yang kamu sukai", "Tarik YouTube Liked jadi playlist, dengan filter otomatis yang menyapu Shorts, podcast, dan video non-musik."],
  ["ARTIS", "Halaman Profil Artis", "Lagu populer, rilisan, dan koleksi lokalmu dari satu artis di satu tempat."],
  ["MIX", "Mix Playlist", "Gabungkan beberapa playlist dan Favorit jadi satu campuran baru tanpa lagu dobel."],
  ["LIRIK", "Sinkron & terjemahan", "Lirik berjalan mengikuti lagu, bisa diterjemahkan, termasuk di tampilan Fullscreen."],
  ["OFFLINE", "Cache lagu", "Unduh lagu ke perangkat supaya tetap bisa diputar saat sinyal hilang."],
  ["STATISTIK", "Heatmap 12 minggu", "Lihat jam dengar, lagu dan artis teratas, serta hari paling ramai. Di Android disusun sebagai kalender Senin–Minggu."],
  ["LOKAL", "Datamu di perangkatmu", "Pustaka disimpan di SQLite lokal. Akun dan sinkron lintas perangkat lewat Supabase sifatnya opsional."],
] as const;

export default async function Beranda() {
  const [rilis, operators] = await Promise.all([ambilRilis(), fetchCoreOperators()]);

  const skema = {
    "@context": "https://schema.org",
    "@type": "SoftwareApplication",
    name: "Kaset",
    applicationCategory: "MultimediaApplication",
    operatingSystem: "Windows 10/11, Android 8.0+",
    url: SITE_URL,
    downloadUrl: rilis.halaman,
    softwareVersion: VERSI,
    license: "https://opensource.org/license/mit",
    inLanguage: "id",
    isAccessibleForFree: true,
    offers: { "@type": "Offer", price: "0", priceCurrency: "IDR" },
  };

  return (
    <main id="isi">
      <script
        type="application/ld+json"
        dangerouslySetInnerHTML={{ __html: JSON.stringify(skema).replace(/</g, "\\u003c") }}
      />

      <section className="hero">
        <div className="wrap hero-grid">
          <div>
            <p className="section-head mono">
              <b>00</b> Terminal musik pribadi · Windows & Android
            </p>
            <h1>
              <span>Pegang sinyalmu.</span> <em>Matikan bisingnya.</em>
            </h1>
            <p className="lead">
              Musik tanpa iklan dari katalog YouTube Music. Native: Rust + GPUI di Windows, Kotlin +
              Jetpack Compose di Android. Tanpa Electron, tanpa WebView.
            </p>
            <div className="hero-actions">
              <HeroDownload rilis={rilis} />
              <a href="#unduh" className="btn btn-ghost btn-lg">
                Semua unduhan
              </a>
            </div>
            <p className="note mono">v{VERSI} · Gratis · Open source (MIT)</p>
          </div>
          <CassetteDeck />
        </div>
        <div className="hazard" aria-hidden="true" />
      </section>

      <Seksi id="audio" no="01" label="Audio Engine" judul="Suaranya kamu yang atur." pengantar="Setelan suara yang sama tersedia di Desktop dan Android.">
        <Daftar isi={AUDIO} />
      </Seksi>

      <Seksi id="dek" no="02" label="Dek Kaset C-60" judul="Kasetnya beneran kerja." pengantar="Dek yang seragam di Desktop dan Android, bukan sekadar hiasan sampul.">
        <ul className="specs mono">
          <li>Bodi chamfer 4 baut</li>
          <li>Reel 6 gigi, melambat halus saat jeda</li>
          <li>Gulungan pita mengikuti progres lagu</li>
          <li>Skala 0 – 50 – 100</li>
          <li>Layar LCD</li>
          <li>Chip status audio yang aktif</li>
        </ul>
        <Model3D />
      </Seksi>

      <Seksi id="desktop" no="03" label="Daily driver" judul="Enak dipakai seharian di Windows.">
        <Daftar isi={DESKTOP} />
        <dl className="keys">
          {PINTASAN.map(([k, v]) => (
            <div key={k}>
              <dt className="mono">{k}</dt>
              <dd>{v}</dd>
            </div>
          ))}
        </dl>
      </Seksi>

      <Seksi id="pustaka" no="04" label="Katalog & pustaka" judul="Koleksimu, dirapikan.">
        <Daftar isi={PUSTAKA} />
      </Seksi>

      <Seksi id="tampilan" no="05" label="Tampilan" judul="Dua tema bawaan." pengantar="Gelap Endfield Terminal atau terang Terminal Kertas. Coba langsung di halaman ini.">
        <p className="theme-try">
          <ThemeToggle />
        </p>
        <Showcase />
      </Seksi>

      <Seksi id="mesin" no="06" label="Arsitektur" judul="Satu inti, dua aplikasi native.">
        <div className="arch mono">
          <div className="panel arch-core">
            <b>kaset-core</b>
            <span>Rust · audio, antrean, katalog, lirik, SQLite, sinkron</span>
          </div>
          <div className="panel">
            <b>Desktop · Windows x64</b>
            <span>Rust + GPUI, tanpa WebView</span>
          </div>
          <div className="panel">
            <b>Android · arm64</b>
            <span>Kotlin + Jetpack Compose + Media3, FFI ke kaset-core lewat UniFFI</span>
          </div>
        </div>
      </Seksi>

      <Seksi id="unduh" no="07" label="Unduh" judul="Pasang Kaset." pengantar="Ambil langsung dari GitHub Releases, atau bangun sendiri dari kode sumbernya.">
        <DownloadCards rilis={rilis} />
        <div className="source">
          <p className="mono muted">Bangun dari sumber (Desktop)</p>
          <pre className="mono">
            <code>{`git clone ${REPO_URL}.git\ncd Kaset-E\ncargo run --release -p kaset-desktop`}</code>
          </pre>
        </div>
      </Seksi>

      <Seksi id="tim" no="08" label="Tim" judul="Orang di balik pitanya.">
        <Team operators={operators} />
      </Seksi>
    </main>
  );
}
