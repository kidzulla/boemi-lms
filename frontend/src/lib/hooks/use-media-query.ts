import { useSyncExternalStore } from "react";

/** Layar desktop menurut docs/DESIGN_SYSTEM.md 6 (≥ 1024 px). */
export const DESKTOP_QUERY = "(min-width: 1024px)";

/**
 * `true` bila media query cocok, ikut berubah saat layar diubah ukurannya.
 * Tanpa `matchMedia` (jsdom) selalu `false`, jadi tes melihat tata letak HP.
 * Dipakai bila HP dan desktop butuh elemen berbeda dengan id/label sama
 * (mis. kolom Kode Ruang Ujian), supaya hanya satu yang ada di DOM.
 */
export function useMediaQuery(query: string): boolean {
  return useSyncExternalStore(
    (onChange) => {
      if (typeof window === "undefined" || !window.matchMedia) return () => undefined;
      const mql = window.matchMedia(query);
      mql.addEventListener("change", onChange);
      return () => mql.removeEventListener("change", onChange);
    },
    () =>
      typeof window !== "undefined" && typeof window.matchMedia === "function"
        ? window.matchMedia(query).matches
        : false,
    () => false,
  );
}
