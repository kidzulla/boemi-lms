import { Link } from "@tanstack/react-router";
import { Fragment, type ReactNode } from "react";

export interface Crumb {
  label: string;
  /** Kosong untuk halaman saat ini. */
  to?: string;
  params?: Record<string, string>;
}

export interface PageHeadProps {
  title: string;
  crumbs?: Crumb[];
  /** Badge di samping judul (status room). */
  badge?: ReactNode;
  description?: ReactNode;
  /** Baris meta kecil dipisah titik tengah (mapel · kelas, N soal, durasi, Room ID). */
  meta?: ReactNode[];
  actions?: ReactNode;
}

/**
 * Kepala halaman area guru (desain 02–09): breadcrumb, judul + badge, deskripsi
 * atau baris meta, dan tombol aksi di kanan (di HP turun ke bawah judul).
 */
export function PageHead({ title, crumbs, badge, description, meta, actions }: PageHeadProps) {
  return (
    <div className="flex flex-col gap-4 lg:flex-row lg:items-end lg:justify-between">
      <div className="flex min-w-0 flex-col gap-2">
        {crumbs && crumbs.length > 0 ? (
          <nav aria-label="Breadcrumb" className="flex flex-wrap items-center gap-2 text-sm">
            {crumbs.map((c, i) => (
              <Fragment key={`${c.label}-${i}`}>
                {i > 0 ? (
                  <span aria-hidden="true" className="text-text-muted">
                    /
                  </span>
                ) : null}
                {c.to ? (
                  <Link
                    to={c.to}
                    params={c.params}
                    className="font-medium text-primary-700 underline-offset-2 hover:underline"
                  >
                    {c.label}
                  </Link>
                ) : (
                  <span aria-current="page" className="max-w-64 truncate text-text-muted">
                    {c.label}
                  </span>
                )}
              </Fragment>
            ))}
          </nav>
        ) : null}
        <div className="flex flex-wrap items-center gap-3">
          <h1 className="min-w-0 break-words text-2xl font-semibold text-text">{title}</h1>
          {badge}
        </div>
        {description ? <p className="text-sm text-text-muted">{description}</p> : null}
        {meta && meta.length > 0 ? (
          <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-sm text-text-muted">
            {meta.map((m, i) => (
              <span key={i} className="inline-flex items-center gap-1">
                {m}
              </span>
            ))}
          </div>
        ) : null}
      </div>
      {actions ? (
        // Banyak aksi (mis. Tulis Soal + tombol AI) turun baris, tidak mendesak judul.
        <div className="flex flex-wrap items-start gap-2 lg:max-w-3/5 lg:shrink-0 lg:justify-end">
          {actions}
        </div>
      ) : null}
    </div>
  );
}
