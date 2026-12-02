import { ListPlus } from "lucide-react";
import type { Ref } from "react";

import { Button } from "@/components/ui/button";
import { AI_BUTTON_LABEL, type AiButtonState } from "@/lib/teacher";

export interface AiGenerateButtonProps {
  state: AiButtonState;
  /** Sisa jatah, atau alasan tombol nonaktif (docs/DESIGN_SYSTEM.md 5.5). */
  hint: string;
  onClick: () => void;
  /** Fokus kembali ke tombol ini saat form ditutup. */
  buttonRef?: Ref<HTMLButtonElement>;
}

const HINT_ID = "ai-generate-hint";

/**
 * Tombol "Buat soal dengan AI" di kepala halaman Tulis Soal. State: aktif
 * dengan sisa jatah, nonaktif (jatah habis, room penuh, batas bulanan,
 * menunggu, draf belum ditinjau), dan tidak tampil. Alasan nonaktif selalu
 * terbaca di bawah tombol, bukan hanya tooltip.
 */
export function AiGenerateButton({ state, hint, onClick, buttonRef }: AiGenerateButtonProps) {
  if (state === "hidden") return null;
  return (
    <div className="flex max-w-64 flex-col gap-1">
      <Button
        ref={buttonRef}
        type="button"
        variant="secondary"
        disabled={state !== "on"}
        aria-describedby={hint ? HINT_ID : undefined}
        onClick={onClick}
      >
        <ListPlus aria-hidden="true" />
        {AI_BUTTON_LABEL}
      </Button>
      {hint ? (
        <p id={HINT_ID} className="text-xs text-text-muted">
          {hint}
        </p>
      ) : null}
    </div>
  );
}
