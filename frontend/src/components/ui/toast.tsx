import { CheckCircle2, Info, TriangleAlert, X, XCircle } from "lucide-react";
import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";

import { cn } from "@/lib/utils";

export type ToastVariant = "success" | "error" | "info" | "warning";

export interface ToastInput {
  title: string;
  description?: string;
  variant?: ToastVariant;
}

interface ToastItem extends ToastInput {
  id: number;
  variant: ToastVariant;
}

interface ToastContextValue {
  toast: (input: ToastInput) => void;
}

const ToastContext = createContext<ToastContextValue | null>(null);

/** Lama toast tampil sebelum hilang sendiri (jeda saat disentuh/difokus). */
export const TOAST_DURATION_MS = 5000;

const VARIANT_STYLE: Record<ToastVariant, { icon: typeof Info; iconClass: string; label: string }> =
  {
    success: { icon: CheckCircle2, iconClass: "text-success-600", label: "Berhasil" },
    error: { icon: XCircle, iconClass: "text-danger-600", label: "Gagal" },
    info: { icon: Info, iconClass: "text-primary-600", label: "Info" },
    warning: { icon: TriangleAlert, iconClass: "text-warning-600", label: "Peringatan" },
  };

/**
 * Provider toast + `useToast()`. Ditulis tanpa Radix supaya halaman ujian
 * tetap di bawah 150 KB gzip (docs/TRD.md 8). Status selalu punya ikon +
 * teks, bukan warna saja (docs/DESIGN_SYSTEM.md 4); toast gagal diumumkan
 * sebagai `alert`, lainnya `status`.
 */
export function ToastProvider({ children }: { children: ReactNode }) {
  const [items, setItems] = useState<ToastItem[]>([]);

  const toast = useCallback((input: ToastInput) => {
    setItems((list) => [...list, { id: Date.now() + Math.random(), variant: "info", ...input }]);
  }, []);

  const remove = useCallback(
    (id: number) => setItems((list) => list.filter((t) => t.id !== id)),
    [],
  );
  const value = useMemo(() => ({ toast }), [toast]);

  return (
    <ToastContext.Provider value={value}>
      {children}
      <section
        aria-label="Notifikasi"
        className="pointer-events-none fixed bottom-4 right-4 z-[60] flex w-[calc(100%-2rem)] max-w-sm flex-col gap-2"
      >
        {items.map((item) => (
          <ToastView key={item.id} item={item} onClose={remove} />
        ))}
      </section>
    </ToastContext.Provider>
  );
}

function ToastView({ item, onClose }: { item: ToastItem; onClose: (id: number) => void }) {
  const style = VARIANT_STYLE[item.variant];
  const Icon = style.icon;
  const [paused, setPaused] = useState(false);
  const remaining = useRef(TOAST_DURATION_MS);

  useEffect(() => {
    if (paused) return;
    const started = Date.now();
    const timer = window.setTimeout(() => onClose(item.id), remaining.current);
    return () => {
      window.clearTimeout(timer);
      remaining.current = Math.max(remaining.current - (Date.now() - started), 1000);
    };
  }, [paused, item.id, onClose]);

  return (
    <div
      role={item.variant === "error" || item.variant === "warning" ? "alert" : "status"}
      onPointerEnter={() => setPaused(true)}
      onPointerLeave={() => setPaused(false)}
      onFocus={() => setPaused(true)}
      onBlur={() => setPaused(false)}
      className="pointer-events-auto flex items-start gap-3 rounded-md border border-border bg-surface p-3 shadow-card"
    >
      <Icon className={cn("mt-0.5 size-5 shrink-0", style.iconClass)} aria-hidden="true" />
      <div className="flex min-w-0 flex-1 flex-col gap-0.5">
        <p className="text-sm font-medium text-text">
          <span className="sr-only">{style.label}: </span>
          {item.title}
        </p>
        {item.description ? <p className="text-sm text-text-muted">{item.description}</p> : null}
      </div>
      <button
        type="button"
        aria-label="Tutup notifikasi"
        onClick={() => onClose(item.id)}
        className="flex size-8 shrink-0 items-center justify-center rounded-md text-text-muted hover:bg-surface-muted hover:text-text"
      >
        <X className="size-4" aria-hidden="true" />
      </button>
    </div>
  );
}

/** Tampilan statis satu toast (untuk Storybook/dokumentasi). */
export function ToastPreview({ title, description, variant = "info" }: ToastInput) {
  const style = VARIANT_STYLE[variant];
  const Icon = style.icon;
  return (
    <div
      role="status"
      className="flex w-full max-w-sm items-start gap-3 rounded-md border border-border bg-surface p-3 shadow-card"
    >
      <Icon className={cn("mt-0.5 size-5 shrink-0", style.iconClass)} aria-hidden="true" />
      <div className="flex min-w-0 flex-1 flex-col gap-0.5">
        <p className="text-sm font-medium text-text">{title}</p>
        {description ? <p className="text-sm text-text-muted">{description}</p> : null}
      </div>
      <button
        type="button"
        aria-label="Tutup notifikasi"
        className="flex size-8 shrink-0 items-center justify-center rounded-md text-text-muted"
      >
        <X className="size-4" aria-hidden="true" />
      </button>
    </div>
  );
}

/** Penanda tempat antrean toast; disediakan oleh `ToastProvider`, dipasang di layout. */
export function Toaster() {
  return null;
}

// eslint-disable-next-line react-refresh/only-export-components
export function useToast(): ToastContextValue {
  const ctx = useContext(ToastContext);
  if (!ctx) {
    // Di luar provider (tes unit komponen kecil): toast diabaikan.
    return { toast: () => undefined };
  }
  return ctx;
}
