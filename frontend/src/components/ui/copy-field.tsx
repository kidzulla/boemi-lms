import { Check, Copy } from "lucide-react";
import { useEffect, useId, useRef, useState } from "react";

import { cn } from "@/lib/utils";

export interface CopyFieldProps {
  label: string;
  value: string;
  /** Tampilkan nilai dengan font mono (Room ID). */
  mono?: boolean;
  /** Teks tambahan di bawah nilai. */
  hint?: string;
  className?: string;
}

const COPIED_MS = 2000;

/** Salin ke clipboard; fallback `execCommand` untuk browser lama. */
// eslint-disable-next-line react-refresh/only-export-components
export async function copyText(text: string): Promise<boolean> {
  try {
    if (navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(text);
      return true;
    }
  } catch {
    // fallback di bawah
  }
  try {
    const ta = document.createElement("textarea");
    ta.value = text;
    ta.setAttribute("readonly", "");
    ta.className = "sr-only";
    document.body.appendChild(ta);
    ta.select();
    const ok = document.execCommand("copy");
    document.body.removeChild(ta);
    return ok;
  } catch {
    return false;
  }
}

/** Nilai siap salin satu klik (docs/DESIGN_SYSTEM.md 5 `CopyField`): default, tersalin. */
export function CopyField({ label, value, mono = false, hint, className }: CopyFieldProps) {
  const id = useId();
  const [copied, setCopied] = useState(false);
  const timer = useRef<number | undefined>(undefined);

  useEffect(() => () => window.clearTimeout(timer.current), []);

  const onCopy = async () => {
    const ok = await copyText(value);
    if (!ok) return;
    setCopied(true);
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => setCopied(false), COPIED_MS);
  };

  return (
    <div className={cn("flex flex-col gap-1", className)}>
      <label htmlFor={id} className="text-sm font-medium text-text">
        {label}
      </label>
      <div className="flex items-stretch gap-2">
        <input
          id={id}
          readOnly
          value={value}
          onFocus={(e) => e.currentTarget.select()}
          className={cn(
            "h-10 min-w-0 flex-1 rounded-md border border-border bg-surface-muted px-3 text-base text-text",
            mono && "font-mono tracking-widest",
          )}
        />
        <button
          type="button"
          aria-label={copied ? "Tersalin" : `Salin ${label}`}
          onClick={() => void onCopy()}
          className={cn(
            "flex h-10 shrink-0 items-center gap-2 rounded-md border px-3 text-sm font-medium transition-colors",
            copied
              ? "border-success-600/30 bg-success-50 text-success-600"
              : "border-border bg-surface text-text hover:bg-surface-muted",
          )}
        >
          {copied ? (
            <Check className="size-4" aria-hidden="true" />
          ) : (
            <Copy className="size-4" aria-hidden="true" />
          )}
          <span aria-live="polite">{copied ? "Tersalin" : "Salin"}</span>
        </button>
      </div>
      {hint ? <p className="text-sm text-text-muted">{hint}</p> : null}
    </div>
  );
}
