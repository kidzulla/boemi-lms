import { useEffect, useId, useRef, useState, type KeyboardEvent, type PointerEvent } from "react";

import {
  buildPalette,
  contrastRatioWithWhite,
  hexToHsv,
  hsvToHex,
  normalizeHex,
  PALETTE_STEPS,
  PRESET_COLORS,
  passesAA,
  pureHueHex,
  AA_MIN_CONTRAST,
} from "@/lib/branding/palette";
import { cn } from "@/lib/utils";
import { TextField } from "./text-field";

export interface BrandColorFieldProps {
  /** `#rrggbb` huruf kecil. */
  value: string;
  onChange: (hex: string) => void;
  /** Error dari server (`COLOR_CONTRAST_TOO_LOW`). */
  error?: string;
  disabled?: boolean;
}

export const CONTRAST_ERROR = "Warna ini terlalu terang/gelap untuk dibaca. Pilih warna lain.";
export const HEX_ERROR = "Kode hex tidak valid";
const CAPTION =
  "Dipakai untuk tombol utama, menu aktif, dan status Aktif. Warna status lain tidak ikut berubah.";

const KEY_STEP = 0.02;
const FULL_HEX_RE = /^#?[0-9a-fA-F]{6}$/;

/**
 * Pemilih warna merek tanpa library luar (docs/DESIGN_SYSTEM.md 3 & 5):
 * area gradasi S/V + slider rona + input hex + 8 warna populer + skala 50–900.
 * Rasio kontras tidak pernah ditampilkan; tingkat < 4,5:1 dicoret dan disabled.
 */
export function BrandColorField({
  value,
  onChange,
  error,
  disabled = false,
}: BrandColorFieldProps) {
  const id = useId();
  const [hsv, setHsv] = useState(() => hexToHsv(value));
  const [hexInput, setHexInput] = useState(value);
  const [hexError, setHexError] = useState<string | undefined>();
  const areaRef = useRef<HTMLDivElement>(null);
  const dragging = useRef(false);
  /** Hex terakhir yang dikirim ke `onChange`; perubahan dari luar dibedakan dari sini. */
  const lastEmitted = useRef(value);

  // Sinkronkan state internal bila nilai dari luar berubah (reset form, data server).
  useEffect(() => {
    if (value === lastEmitted.current) return;
    lastEmitted.current = value;
    setHsv(hexToHsv(value));
    setHexInput(value);
    setHexError(undefined);
  }, [value]);

  const emit = (hex: string) => {
    lastEmitted.current = hex;
    onChange(hex);
  };

  const commit = (next: { h: number; s: number; v: number }) => {
    setHsv(next);
    const hex = hsvToHex(next);
    setHexInput(hex);
    setHexError(undefined);
    emit(hex);
  };

  const pick = (hex: string) => {
    setHsv(hexToHsv(hex));
    setHexInput(hex);
    setHexError(undefined);
    emit(hex);
  };

  const pointToSv = (clientX: number, clientY: number) => {
    const rect = areaRef.current?.getBoundingClientRect();
    if (!rect || rect.width === 0 || rect.height === 0) return null;
    const s = Math.min(Math.max((clientX - rect.left) / rect.width, 0), 1);
    const v = 1 - Math.min(Math.max((clientY - rect.top) / rect.height, 0), 1);
    return { s, v };
  };

  const onAreaPointerDown = (e: PointerEvent<HTMLDivElement>) => {
    if (disabled) return;
    dragging.current = true;
    e.currentTarget.setPointerCapture(e.pointerId);
    const sv = pointToSv(e.clientX, e.clientY);
    if (sv) commit({ ...hsv, ...sv });
    areaRef.current?.querySelector<HTMLElement>("[role='slider']")?.focus();
  };
  const onAreaPointerMove = (e: PointerEvent<HTMLDivElement>) => {
    if (!dragging.current) return;
    const sv = pointToSv(e.clientX, e.clientY);
    if (sv) commit({ ...hsv, ...sv });
  };
  const onAreaPointerUp = (e: PointerEvent<HTMLDivElement>) => {
    dragging.current = false;
    if (e.currentTarget.hasPointerCapture(e.pointerId))
      e.currentTarget.releasePointerCapture(e.pointerId);
  };

  const onHandleKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (disabled) return;
    const delta = e.shiftKey ? KEY_STEP * 5 : KEY_STEP;
    let { s, v } = hsv;
    switch (e.key) {
      case "ArrowLeft":
        s = Math.max(0, s - delta);
        break;
      case "ArrowRight":
        s = Math.min(1, s + delta);
        break;
      case "ArrowUp":
        v = Math.min(1, v + delta);
        break;
      case "ArrowDown":
        v = Math.max(0, v - delta);
        break;
      default:
        return;
    }
    e.preventDefault();
    commit({ ...hsv, s, v });
  };

  const onHexChange = (raw: string) => {
    setHexInput(raw);
    // Hanya `#rrggbb` lengkap yang diterapkan; `#rgb` ditolak agar tidak berubah di tengah mengetik.
    const normalized = FULL_HEX_RE.test(raw.trim()) ? normalizeHex(raw) : null;
    if (!normalized) {
      setHexError(HEX_ERROR);
      return;
    }
    setHexError(undefined);
    if (normalized !== value) {
      setHsv(hexToHsv(normalized));
      emit(normalized);
    }
  };

  const palette = buildPalette(value);
  const lowContrast = !passesAA(value);
  const contrastMessage = lowContrast ? CONTRAST_ERROR : error;

  return (
    <fieldset className="flex flex-col gap-4" disabled={disabled}>
      <legend className="text-sm font-medium text-text">Warna utama</legend>

      <div className="grid gap-4 sm:grid-cols-[minmax(0,1fr)_minmax(0,1fr)]">
        <div className="flex flex-col gap-3">
          {/* Area gradasi saturasi (kiri→kanan) × kecerahan (bawah→atas) */}
          <div
            ref={areaRef}
            onPointerDown={onAreaPointerDown}
            onPointerMove={onAreaPointerMove}
            onPointerUp={onAreaPointerUp}
            onPointerCancel={onAreaPointerUp}
            className="relative h-40 w-full touch-none select-none overflow-hidden rounded-md border border-border"
            style={{
              backgroundColor: pureHueHex(hsv.h),
              backgroundImage:
                "linear-gradient(to top, rgb(0 0 0), transparent), linear-gradient(to right, rgb(255 255 255), transparent)",
            }}
          >
            <div
              role="slider"
              tabIndex={disabled ? -1 : 0}
              aria-label="Saturasi dan kecerahan"
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={Math.round(hsv.v * 100)}
              aria-valuetext={value}
              onKeyDown={onHandleKeyDown}
              className="absolute size-5 -translate-x-1/2 -translate-y-1/2 rounded-full border-2 border-neutral-0 shadow-card ring-1 ring-neutral-900/30"
              style={{
                left: `${hsv.s * 100}%`,
                top: `${(1 - hsv.v) * 100}%`,
                backgroundColor: value,
              }}
            />
          </div>

          <input
            type="range"
            min={0}
            max={360}
            step={1}
            value={Math.round(hsv.h)}
            aria-label="Rona warna"
            aria-valuetext={`${Math.round(hsv.h)}°`}
            onChange={(e) => commit({ ...hsv, h: Number(e.target.value) })}
            className="h-3 w-full cursor-pointer appearance-none rounded-full border border-border"
            style={{
              background:
                "linear-gradient(to right, rgb(255 0 0), rgb(255 255 0), rgb(0 255 0), rgb(0 255 255), rgb(0 0 255), rgb(255 0 255), rgb(255 0 0))",
            }}
          />
        </div>

        <div className="flex flex-col gap-3">
          {/* Top-aligned so the hex error below the field does not push the swatch down;
              mt-6 = label line (20px) + gap-1 (4px), level with the input. */}
          <div className="flex items-start gap-3">
            <div
              aria-hidden="true"
              className="mt-6 size-10 shrink-0 rounded-md border border-border"
              style={{ backgroundColor: value }}
            />
            <div className="flex-1">
              <TextField
                id={`${id}-hex`}
                label="Kode hex"
                value={hexInput}
                onChange={(e) => onHexChange(e.target.value)}
                error={hexError}
                spellCheck={false}
                autoComplete="off"
                maxLength={7}
                className="font-mono"
              />
            </div>
          </div>

          <div className="flex flex-col gap-1">
            <p className="text-sm font-medium text-text">Warna populer</p>
            <div role="group" aria-label="Warna populer" className="flex flex-wrap gap-2">
              {PRESET_COLORS.map((preset) => {
                const pressed = preset.hex === value;
                return (
                  <button
                    key={preset.hex}
                    type="button"
                    aria-label={`${preset.name} ${preset.hex}`}
                    aria-pressed={pressed}
                    title={preset.name}
                    onClick={() => pick(preset.hex)}
                    className={cn(
                      "size-8 rounded-md border-2 transition-transform",
                      pressed ? "scale-110 border-text" : "border-neutral-0 ring-1 ring-border",
                    )}
                    style={{ backgroundColor: preset.hex }}
                  />
                );
              })}
            </div>
          </div>
        </div>
      </div>

      <div className="flex flex-col gap-1">
        <p className="text-sm font-medium text-text">Skala 50–900</p>
        <div
          role="group"
          aria-label="Skala warna"
          className="grid grid-cols-5 gap-1 sm:grid-cols-10"
        >
          {PALETTE_STEPS.map((step) => {
            const hex = palette[step];
            const ok = contrastRatioWithWhite(hex) >= AA_MIN_CONTRAST;
            const selected = hex === value;
            return (
              <button
                key={step}
                type="button"
                disabled={!ok}
                aria-label={ok ? `${step} ${hex}` : `${step} ${hex}, kontras kurang`}
                aria-pressed={selected}
                onClick={() => pick(hex)}
                className={cn(
                  "flex h-12 flex-col items-center justify-end rounded-sm border pb-1 text-xs font-medium",
                  selected ? "border-text" : "border-border",
                  ok ? "text-neutral-0" : "cursor-not-allowed text-neutral-700 opacity-50",
                )}
                style={{ backgroundColor: hex }}
              >
                <span className={cn(!ok && "line-through")}>{step}</span>
              </button>
            );
          })}
        </div>
      </div>

      {contrastMessage ? (
        <p role="alert" className="text-sm text-danger-600">
          {contrastMessage}
        </p>
      ) : null}
      <p className="text-sm text-text-muted">{CAPTION}</p>
    </fieldset>
  );
}
