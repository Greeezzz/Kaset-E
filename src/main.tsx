import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

// Font self-host lewat @fontsource: di-bundle dari node_modules, BUKAN dari CDN,
// supaya aplikasi tetap benar saat offline (DESIGN-ENDFIELD §4).
// Hanya bobot yang benar-benar dipakai, supaya bundle tidak membengkak.
import "@fontsource/barlow-condensed/500.css";
import "@fontsource/barlow-condensed/600.css";
import "@fontsource/barlow-condensed/700.css";
import "@fontsource/ibm-plex-sans/400.css";
import "@fontsource/ibm-plex-sans/500.css";
import "@fontsource/ibm-plex-mono/400.css";
import "@fontsource/ibm-plex-mono/500.css";
// 600/700 dipakai label HUD (kepala panel, angka besar). Tanpa ini browser
// memalsukan tebal (synthetic bold) dan huruf mono jadi kabur.
import "@fontsource/ibm-plex-mono/600.css";
import "@fontsource/ibm-plex-mono/700.css";

import { App } from "./app/App";
import "./styles/global.css";
import { applyStoredTheme } from "./lib/theme";
import { applyStoredGrid } from "./lib/grid";

// Terapkan tema & grid tersimpan SEBELUM render pertama supaya tidak ada
// kedipan warna atau grid yang muncul-hilang saat aplikasi dibuka.
applyStoredTheme();
applyStoredGrid();

const rootEl = document.getElementById("root");
if (!rootEl) throw new Error("#root tidak ditemukan di index.html");

createRoot(rootEl).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
