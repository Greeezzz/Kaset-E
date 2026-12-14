"use client";

/** Ganti tema Gelap ↔ Terminal Kertas. Status awal dipasang skrip di <head>. */
export function ThemeToggle({ className = "" }: { readonly className?: string }) {
  function ganti() {
    const root = document.documentElement;
    const baru = root.dataset.theme === "light" ? "dark" : "light";
    root.dataset.theme = baru;
    document
      .querySelector('meta[name="theme-color"]')
      ?.setAttribute("content", baru === "light" ? "#F3F2EC" : "#14161A");
    try {
      localStorage.setItem("kaset-tema", baru);
    } catch {
      /* mode privat: tema tetap berganti, hanya tidak diingat */
    }
  }

  return (
    <button type="button" onClick={ganti} className={`btn btn-ghost ${className}`}>
      <span aria-hidden="true" className="theme-swatch" />
      <span className="only-dark">
        <span className="sr-only">Ganti ke tema </span>Kertas
      </span>
      <span className="only-light">
        <span className="sr-only">Ganti ke tema </span>Gelap
      </span>
    </button>
  );
}
