import type { ReactNode } from "react";

interface Props {
  kode?: string;
  title: string;
  hint?: string;
  action?: ReactNode;
}

/**
 * Keadaan kosong bersama: kode mono kecil, judul display, keterangan, aksi.
 *
 * Dipakai di pencarian, antrean, riwayat, dan playlist. Bingkainya bergaris
 * putus-putus dengan kurung sudut supaya terbaca sebagai "slot kosong", bukan
 * sebagai kartu berisi.
 */
export function EmptyState({ kode, title, hint, action }: Props) {
  return (
    <div className="bracketed empty page-enter">
      {kode && (
        <span className="empty-kode" aria-hidden="true">
          {kode}
        </span>
      )}
      <h3 className="empty-title">{title}</h3>
      {hint && <p className="empty-hint">{hint}</p>}
      {action}
    </div>
  );
}
