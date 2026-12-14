"use client";

import dynamic from "next/dynamic";
import { Component, useState, type ReactNode } from "react";

/* three.js + model baru diunduh setelah tombol ditekan, jadi halaman awal tetap ringan. */
const Deck3D = dynamic(() => import("@/components/Deck3D").then((m) => m.KasetDeck3D), {
  ssr: false,
  loading: () => <p className="note mono">Memuat model 3D…</p>,
});

class Jaring extends Component<{ children: ReactNode }, { gagal: boolean }> {
  override state = { gagal: false };
  static getDerivedStateFromError() {
    return { gagal: true };
  }
  override render() {
    return this.state.gagal ? (
      <p className="callout">Model 3D tidak bisa dimuat di perangkat ini.</p>
    ) : (
      this.props.children
    );
  }
}

export function Model3D() {
  const [buka, setBuka] = useState(false);
  return buka ? (
    <Jaring>
      <Deck3D className="model3d" />
    </Jaring>
  ) : (
    <button type="button" className="btn btn-ghost btn-lg" onClick={() => setBuka(true)}>
      Lihat model 3D kasetnya <span className="mono muted">± 0,5 MB</span>
    </button>
  );
}
