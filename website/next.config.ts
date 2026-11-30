import type { NextConfig } from "next";

/**
 * Landing page Kaset berdiri sendiri di dalam `website/`.
 * Tidak ada aset gambar atau font eksternal saat runtime: semua grafik adalah
 * SVG prosedural dan semua huruf dilayani dari `public/fonts`.
 */
const nextConfig: NextConfig = {
  reactStrictMode: true,
  poweredByHeader: false,
  // Repo root punya package-lock sendiri; kunci root Turbopack ke folder ini
  // supaya resolusi modul tidak menyeberang ke workspace Vite.
  turbopack: {
    root: process.cwd(),
  },
  // Repo ini sudah punya docs/AGENTS.md untuk kontributor; Next tidak perlu
  // menulis berkas panduan tambahan di dalam `website/`.
  agentRules: false,
  images: {
    // Tidak ada gambar raster eksternal; OG card disajikan sebagai berkas statis.
    unoptimized: true,
  },
};

export default nextConfig;
