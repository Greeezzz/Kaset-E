"use client";

import Image from "next/image";
import Link from "next/link";
import { useRef } from "react";
import { ThemeToggle } from "@/components/ThemeToggle";
import { VERSI } from "@/lib/site";

const MENU = [
  ["01", "Audio", "/#audio"],
  ["02", "Dek", "/#dek"],
  ["03", "Desktop", "/#desktop"],
  ["04", "Pustaka", "/#pustaka"],
  ["05", "Tampilan", "/#tampilan"],
  ["06", "Mesin", "/#mesin"],
  ["07", "Unduh", "/#unduh"],
] as const;

export function Nav() {
  const menu = useRef<HTMLDetailsElement>(null);
  const tutup = () => menu.current?.removeAttribute("open");

  return (
    <header className="nav">
      <div className="wrap nav-row">
        <Link href="/" className="brand">
          <Image src="/kaset-icon.webp" alt="" width={28} height={28} priority />
          <span>KASET</span>
          <span className="tag mono">v{VERSI}</span>
        </Link>

        <nav aria-label="Menu utama" className="nav-links">
          {MENU.map(([no, label, href]) => (
            <Link key={href} href={href} className="mono">
              <b>{no}</b> {label}
            </Link>
          ))}
        </nav>

        <div className="nav-actions">
          <ThemeToggle />
          <Link href="/#unduh" className="btn btn-primary nav-cta">
            Unduh
          </Link>
          <details ref={menu} className="nav-menu">
            <summary className="btn btn-ghost" aria-label="Menu">
              <span aria-hidden="true" className="burger" />
            </summary>
            <nav aria-label="Menu ponsel">
              {MENU.map(([no, label, href]) => (
                <Link key={href} href={href} onClick={tutup} className="mono">
                  <b>{no}</b> {label}
                </Link>
              ))}
            </nav>
          </details>
        </div>
      </div>
    </header>
  );
}
