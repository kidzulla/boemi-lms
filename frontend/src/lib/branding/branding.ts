import type { BrandingResponse } from "@/api/client";

/**
 * Bentuk respons `GET /public/branding` (docs/DESIGN_SYSTEM.md 3) dengan
 * semua field opsional dinormalkan ke `null`. S1 memanggil endpoint; palet
 * OKLCH, localStorage, dan favicon diisi di S2 (ADR-10).
 */
export interface Branding {
  name: string;
  logo_url: string | null;
  favicon_url: string | null;
  primary_color: string | null;
  login_bg_url: string | null;
  login_welcome_text: string | null;
  app_version: string;
}

/** Nilai sebelum setup selesai: tanpa nama sekolah, tanpa logo, warna default token. */
export function toBranding(res: BrandingResponse): Branding {
  return {
    name: res.name,
    logo_url: res.logo_url ?? null,
    favicon_url: res.favicon_url ?? null,
    primary_color: res.primary_color,
    login_bg_url: res.login_bg_url ?? null,
    login_welcome_text: res.login_welcome_text ?? null,
    app_version: res.app_version,
  };
}

export const neutralBranding: Branding = {
  name: "",
  logo_url: null,
  favicon_url: null,
  primary_color: null,
  login_bg_url: null,
  login_welcome_text: null,
  app_version: "",
};
