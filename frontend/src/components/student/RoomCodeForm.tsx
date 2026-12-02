import { CircleAlert } from "lucide-react";
import { useEffect, useRef, useState, type FormEvent } from "react";

import { Button } from "@/components/ui/button";
import { ROOM_CODE_LENGTH, isRoomCodeShape, normalizeRoomCode } from "@/lib/student/room-code";
import { cn } from "@/lib/utils";

export interface RoomCodeFormProps {
  onSubmit: (code: string) => void;
  pending?: boolean;
  /** Pesan dari server: "Room tidak tersedia" / "Kamu sudah mengerjakan ujian ini". */
  error?: string;
  /** Kode awal (mis. dari link room yang tidak tersedia). */
  defaultCode?: string;
  /** Hapus pesan server saat siswa mengetik ulang. */
  onEdit?: () => void;
  /**
   * `inline`: kartu dengan kolom + tombol sebaris (beranda desktop);
   * `sheet`: kolom besar di tengah + tombol selebar layar (bottom sheet HP).
   */
  variant?: "inline" | "sheet";
  autoFocus?: boolean;
}

export const ROOM_CODE_SHAPE_MESSAGE = "Kode ruang ujian terdiri dari 6 huruf/angka.";
export const ROOM_CODE_HINT = "Masukkan 6 karakter Room ID dari gurumu.";

/** Kolom Kode Ruang Ujian (FR-16); pesan error menggantikan teks bantuan. */
export function RoomCodeForm({
  onSubmit,
  pending = false,
  error,
  defaultCode = "",
  onEdit,
  variant = "inline",
  autoFocus = false,
}: RoomCodeFormProps) {
  const [code, setCode] = useState(() => normalizeRoomCode(defaultCode).slice(0, ROOM_CODE_LENGTH));
  const [localError, setLocalError] = useState<string | undefined>();
  const message = localError ?? error;
  const inputRef = useRef<HTMLInputElement>(null);
  // `<dialog>.showModal()` memfokuskan tombol pertama (Tutup) setelah mount,
  // jadi fokus ke kolom kode dipindah sesudahnya, bukan lewat atribut autofocus.
  useEffect(() => {
    if (!autoFocus) return;
    const id = requestAnimationFrame(() => inputRef.current?.focus());
    return () => cancelAnimationFrame(id);
  }, [autoFocus]);
  const sheet = variant === "sheet";

  const submit = (e: FormEvent) => {
    e.preventDefault();
    const normalized = normalizeRoomCode(code);
    if (!isRoomCodeShape(normalized)) {
      setLocalError(ROOM_CODE_SHAPE_MESSAGE);
      return;
    }
    setLocalError(undefined);
    onSubmit(normalized);
  };

  const button = (
    <Button type="submit" size="lg" loading={pending} className={sheet ? "w-full" : "shrink-0"}>
      Masuk
    </Button>
  );

  return (
    <form
      onSubmit={submit}
      noValidate
      className={cn(
        "flex flex-col gap-3",
        !sheet && "rounded-lg border border-border bg-surface p-4",
        sheet && "gap-4",
      )}
    >
      <div className="flex flex-col gap-3">
        <label htmlFor="room-code" className="text-sm font-semibold text-text">
          Kode Ruang Ujian
        </label>
        <div className="flex gap-2">
          <input
            ref={inputRef}
            id="room-code"
            value={code}
            onChange={(e) => {
              setCode(normalizeRoomCode(e.target.value).slice(0, ROOM_CODE_LENGTH));
              setLocalError(undefined);
              onEdit?.();
            }}
            placeholder="K7M4QX"
            autoComplete="off"
            autoCapitalize="characters"
            spellCheck={false}
            inputMode="text"
            maxLength={ROOM_CODE_LENGTH}
            aria-invalid={message ? true : undefined}
            aria-describedby="room-code-hint"
            className={cn(
              "h-12 min-w-0 flex-1 rounded-md border bg-surface px-3 font-mono text-xl font-semibold uppercase tracking-widest text-text placeholder:text-text-muted",
              sheet && "h-14 text-center",
              message ? "border-2 border-danger-600" : "border-neutral-500",
            )}
          />
          {sheet ? null : button}
        </div>
        {message ? (
          <p
            id="room-code-hint"
            role="alert"
            className="flex items-center gap-1 text-sm font-medium text-danger-600"
          >
            <CircleAlert className="size-4 shrink-0" aria-hidden="true" />
            {message}
          </p>
        ) : (
          <p id="room-code-hint" className="text-sm text-text-muted">
            {ROOM_CODE_HINT}
          </p>
        )}
      </div>
      {sheet ? button : null}
    </form>
  );
}
