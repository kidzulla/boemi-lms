import { useQuery } from "@tanstack/react-query";
import { createContext, useContext, useEffect, useState, type ReactNode } from "react";

import { brandingQueryOptions } from "@/lib/auth/queries";
import { applyBranding, readCachedBranding } from "./applyBranding";
import { neutralBranding, type Branding } from "./branding";

const BrandingContext = createContext<Branding>(neutralBranding);

/**
 * Memuat `GET /public/branding` (ADR-10). Sebelum fetch selesai, nilai dari
 * cache localStorage (`boemi.branding`) dipakai supaya warna sekolah langsung
 * benar; bila belum ada cache, nilai netral. Setelah data datang, palet OKLCH,
 * favicon, dan cache diperbarui lewat `applyBranding`.
 * `value` memaksa nilai tertentu tanpa memanggil server (tes & Storybook).
 */
export function BrandingProvider({ value, children }: { value?: Branding; children: ReactNode }) {
  if (value !== undefined) {
    return <BrandingContext.Provider value={value}>{children}</BrandingContext.Provider>;
  }
  return <FetchedBranding>{children}</FetchedBranding>;
}

function FetchedBranding({ children }: { children: ReactNode }) {
  const [cached] = useState<Branding | null>(() => readCachedBranding());
  const query = useQuery(brandingQueryOptions);
  const branding = query.data ?? cached ?? neutralBranding;

  useEffect(() => {
    // Cache lama hanya dipakai untuk palet; favicon & cache ditulis ulang dari server.
    if (query.data) applyBranding(query.data);
    else if (cached) applyBranding(cached);
  }, [query.data, cached]);

  return <BrandingContext.Provider value={branding}>{children}</BrandingContext.Provider>;
}

// eslint-disable-next-line react-refresh/only-export-components
export function useBranding(): Branding {
  return useContext(BrandingContext);
}

/**
 * Judul tab "{halaman} · {nama sekolah}" (docs/DESIGN_SYSTEM.md 3). Dipanggil
 * di setiap halaman; nama sekolah diambil dari branding.
 */
// eslint-disable-next-line react-refresh/only-export-components
export function usePageTitle(page: string): void {
  const { name } = useBranding();
  useEffect(() => {
    document.title = name ? `${page} · ${name}` : page;
  }, [page, name]);
}
