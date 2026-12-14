"use client";

import { useCallback, useEffect, useRef, useState } from "react";
import { cn } from "@/lib/cn";

const TABS = [
  {
    id: "desktop",
    label: "WINDOWS GPUI",
    command:
      "git clone https://github.com/Greeezzz/Kaset-E.git\ncd Kaset-E\ncargo run --release -p kaset-desktop",
  },
  {
    id: "web",
    label: "LANDING SITE",
    command:
      "git clone https://github.com/Greeezzz/Kaset-E.git\ncd Kaset-E/website && npm install && npm run dev",
  },
] as const;

/**
 * Kotak perintah build dengan tombol salin.
 * Tombol berubah menjadi `COPIED // OK` selama dua detik; bila Clipboard API
 * ditolak (izin/konteks tidak aman), teks tetap bisa disalin manual dan
 * pengguna diberi tahu lewat status yang sama sekali tidak mengklaim sukses.
 */
export function CopyCommandBox() {
  const [activeTab, setActiveTab] = useState<(typeof TABS)[number]["id"]>("desktop");
  const [status, setStatus] = useState<"idle" | "copied" | "failed">("idle");
  const timer = useRef<number | null>(null);

  useEffect(() => {
    return () => {
      if (timer.current !== null) window.clearTimeout(timer.current);
    };
  }, []);

  const active = TABS.find((tab) => tab.id === activeTab) ?? TABS[0];

  const copy = useCallback(async () => {
    try {
      await navigator.clipboard.writeText(active.command);
      setStatus("copied");
    } catch {
      setStatus("failed");
    }
    if (timer.current !== null) window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => setStatus("idle"), 2000);
  }, [active.command]);

  return (
    <div className="border border-line-strong bg-bg">
      <div className="flex flex-wrap items-center gap-px border-b border-line">
        {TABS.map((tab) => (
          <button
            key={tab.id}
            type="button"
            onClick={() => setActiveTab(tab.id)}
            aria-pressed={activeTab === tab.id}
            className={cn(
              "mono-label min-h-11 px-3 transition-colors duration-[120ms]",
              activeTab === tab.id
                ? "bg-accent text-accent-ink"
                : "text-ink-muted hover:text-ink",
            )}
          >
            {tab.label}
          </button>
        ))}
        <button
          type="button"
          onClick={() => void copy()}
          className="mono-label ml-auto flex min-h-11 items-center gap-2 border-l border-line px-3 text-ink transition-colors hover:bg-panel-2"
        >
          {status === "copied" ? "COPIED // OK" : status === "failed" ? "SELECT & COPY" : "COPY"}
        </button>
      </div>

      <pre className="overflow-x-auto p-3 font-mono text-[11.5px] leading-relaxed text-ink">
        <code>{active.command}</code>
      </pre>

      <p className="mono-label border-t border-line px-3 py-2 text-ink-muted" aria-live="polite">
        {status === "copied"
          ? "COMMAND COPIED TO CLIPBOARD"
          : status === "failed"
            ? "CLIPBOARD BLOCKED — SELECT THE TEXT MANUALLY"
            : "REQUIRES RUST STABLE + MSVC (WINDOWS) · ANDROID BUILDS VIA GITHUB ACTIONS"}
      </p>
    </div>
  );
}
