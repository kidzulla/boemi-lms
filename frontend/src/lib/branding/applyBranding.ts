import { neutralBranding, type Branding } from "./branding";
import { buildPalette, cssVarsFor } from "./palette";

export const BRANDING_STORAGE_KEY = "boemi.branding";

/**
 * Terapkan branding ke dokumen (ADR-10, docs/DESIGN_SYSTEM.md 3): palet
 * `--color-primary-*` di `<html>`, favicon, dan cache localStorage.
 * Palet hanya ditulis bila `primary_color` terisi; selain itu token default tetap.
 */
export function applyBranding(branding: Branding): void {
  if (typeof document === "undefined") return;
  const root = document.documentElement;

  if (branding.primary_color) {
    const vars = cssVarsFor(buildPalette(branding.primary_color));
    for (const [name, value] of Object.entries(vars)) root.style.setProperty(name, value);
  }

  setFavicon(branding.favicon_url);
  cacheBranding(branding);
}

function setFavicon(url: string | null): void {
  const existing = document.querySelector<HTMLLinkElement>('link[rel="icon"]');
  if (!url) {
    existing?.remove();
    return;
  }
  const link = existing ?? document.createElement("link");
  link.rel = "icon";
  link.href = url;
  if (!existing) document.head.appendChild(link);
}

function cacheBranding(branding: Branding): void {
  try {
    window.localStorage.setItem(BRANDING_STORAGE_KEY, JSON.stringify(branding));
  } catch {
    // Mode privat / penyimpanan penuh: abaikan, nilai server tetap dipakai.
  }
}

/** Branding dari kunjungan sebelumnya supaya warna sekolah tampil sebelum fetch selesai. */
export function readCachedBranding(): Branding | null {
  try {
    const raw = window.localStorage.getItem(BRANDING_STORAGE_KEY);
    if (!raw) return null;
    const parsed: unknown = JSON.parse(raw);
    if (typeof parsed !== "object" || parsed === null) return null;
    const obj = parsed as Partial<Record<keyof Branding, unknown>>;
    if (typeof obj.name !== "string") return null;
    return {
      ...neutralBranding,
      name: obj.name,
      logo_url: typeof obj.logo_url === "string" ? obj.logo_url : null,
      favicon_url: typeof obj.favicon_url === "string" ? obj.favicon_url : null,
      primary_color: typeof obj.primary_color === "string" ? obj.primary_color : null,
      login_bg_url: typeof obj.login_bg_url === "string" ? obj.login_bg_url : null,
      login_welcome_text:
        typeof obj.login_welcome_text === "string" ? obj.login_welcome_text : null,
      app_version: typeof obj.app_version === "string" ? obj.app_version : "",
    };
  } catch {
    return null;
  }
}
