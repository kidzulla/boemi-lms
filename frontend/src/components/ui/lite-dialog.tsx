import { X } from "lucide-react";
import {
  createContext,
  useContext,
  useEffect,
  useId,
  useRef,
  type ComponentProps,
  type ReactNode,
} from "react";

import { cn } from "@/lib/utils";

import { Button } from "./button";
import type { ConfirmDialogProps } from "./confirm-dialog";

/**
 * Dialog modal di atas elemen `<dialog>` bawaan browser, untuk halaman ujian
 * saja: tanpa Radix supaya halaman ujian tetap di bawah 150 KB gzip
 * (docs/TRD.md 8). API-nya sama dengan `./dialog` (Dialog, DialogContent,
 * DialogHeader, DialogTitle, DialogDescription, DialogFooter). Jangan dipakai
 * untuk form yang berisi Select/Popover Radix: kontennya di-portal ke `body`
 * dan tertutup lapisan atas `<dialog>` modal.
 *
 * `showModal()` memberi fokus terkunci, latar inert, dan Escape; klik latar
 * dan Escape menutup lewat `onOpenChange(false)` seperti Radix.
 */
interface LiteDialogContext {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  titleId: string;
  descriptionId: string;
}

const Ctx = createContext<LiteDialogContext | null>(null);

function useLiteDialog(): LiteDialogContext {
  const ctx = useContext(Ctx);
  if (!ctx) throw new Error("Komponen dialog harus berada di dalam <Dialog>");
  return ctx;
}

export interface LiteDialogProps {
  open: boolean;
  onOpenChange?: (open: boolean) => void;
  children: ReactNode;
}

export function Dialog({ open, onOpenChange = () => undefined, children }: LiteDialogProps) {
  const titleId = useId();
  const descriptionId = useId();
  return (
    <Ctx.Provider value={{ open, onOpenChange, titleId, descriptionId }}>{children}</Ctx.Provider>
  );
}

export interface LiteDialogContentProps extends Omit<ComponentProps<"div">, "role"> {
  /** Sembunyikan tombol X di pojok (dialog yang harus dijawab). */
  hideClose?: boolean;
  role?: "dialog" | "alertdialog";
  size?: "sm" | "md" | "lg";
  /** `bottom`: lembar dari bawah layar (HP), mis. daftar nomor soal. */
  placement?: "center" | "bottom";
}

const SIZE_CLASS: Record<NonNullable<LiteDialogContentProps["size"]>, string> = {
  sm: "max-w-sm",
  md: "max-w-md",
  lg: "max-w-2xl",
};

export function DialogContent({
  className,
  children,
  hideClose = false,
  role = "dialog",
  size = "md",
  placement = "center",
  "aria-live": ariaLive,
  ...props
}: LiteDialogContentProps) {
  const { open, onOpenChange, titleId, descriptionId } = useLiteDialog();
  const ref = useRef<HTMLDialogElement>(null);

  useEffect(() => {
    const dialog = ref.current;
    if (!dialog) return;
    if (open && !dialog.open) {
      if (typeof dialog.showModal === "function") dialog.showModal();
      else dialog.setAttribute("open", "");
    } else if (!open && dialog.open) {
      if (typeof dialog.close === "function") dialog.close();
      else dialog.removeAttribute("open");
    }
    if (!open) return;
    // Kunci gulir halaman di belakang dialog, seperti Radix.
    const root = document.documentElement;
    const previous = root.style.overflow;
    root.style.overflow = "hidden";
    return () => {
      root.style.overflow = previous;
    };
  }, [open]);

  return (
    <dialog
      ref={ref}
      role={role === "alertdialog" ? "alertdialog" : undefined}
      aria-live={ariaLive}
      aria-labelledby={titleId}
      aria-describedby={descriptionId}
      onCancel={(event) => {
        // Escape: biarkan pemilik state yang menutup (bisa ditolak saat memproses).
        event.preventDefault();
        onOpenChange(false);
      }}
      onClick={(event) => {
        // Klik di luar panel mengenai elemen <dialog> itu sendiri (latar).
        if (event.target === ref.current) onOpenChange(false);
      }}
      className={cn(
        "max-h-[calc(100dvh-2rem)] w-[calc(100%-2rem)] overflow-y-auto rounded-lg bg-surface p-0 text-text shadow-card backdrop:bg-neutral-900/50",
        placement === "bottom" ? "mb-0 mt-auto w-full max-w-none rounded-b-none" : "m-auto",
        placement === "center" && SIZE_CLASS[size],
      )}
    >
      {open ? (
        <div className={cn("relative flex flex-col gap-4 p-6", className)} {...props}>
          {children}
          {hideClose ? null : (
            <button
              type="button"
              aria-label="Tutup"
              onClick={() => onOpenChange(false)}
              className="absolute right-3 top-3 flex size-10 items-center justify-center rounded-md text-text-muted hover:bg-surface-muted hover:text-text"
            >
              <X className="size-5" aria-hidden="true" />
            </button>
          )}
        </div>
      ) : null}
    </dialog>
  );
}

export function DialogHeader({ className, ...props }: ComponentProps<"div">) {
  return <div className={cn("flex flex-col gap-1 pr-10", className)} {...props} />;
}

export function DialogTitle({ className, ...props }: ComponentProps<"h2">) {
  const { titleId } = useLiteDialog();
  return (
    <h2 id={titleId} className={cn("text-lg font-semibold text-text", className)} {...props} />
  );
}

export function DialogDescription({ className, ...props }: ComponentProps<"p">) {
  const { descriptionId } = useLiteDialog();
  return <p id={descriptionId} className={cn("text-sm text-text-muted", className)} {...props} />;
}

/** Footer rata kanan (Batal + aksi). */
export function DialogFooter({ className, ...props }: ComponentProps<"div">) {
  return (
    <div
      className={cn("flex flex-col-reverse gap-2 sm:flex-row sm:justify-end", className)}
      {...props}
    />
  );
}

/** `ConfirmDialog` versi ringan untuk halaman ujian; perilaku dan teks sama. */
export function LiteConfirmDialog({
  open,
  onOpenChange,
  title,
  description,
  children,
  confirmLabel,
  cancelLabel = "Batal",
  destructive = false,
  processing = false,
  onConfirm,
  role = "dialog",
}: ConfirmDialogProps) {
  return (
    <Dialog open={open} onOpenChange={(next) => (processing ? undefined : onOpenChange(next))}>
      <DialogContent role={role} hideClose size="sm">
        <DialogHeader>
          <DialogTitle className="text-xl font-bold">{title}</DialogTitle>
        </DialogHeader>
        {description ? (
          <DialogDescription className="text-base text-text">{description}</DialogDescription>
        ) : null}
        {children}
        <DialogFooter className="flex-row flex-wrap justify-end">
          <Button
            type="button"
            variant="secondary"
            disabled={processing}
            onClick={() => onOpenChange(false)}
          >
            {cancelLabel}
          </Button>
          <Button
            type="button"
            variant={destructive ? "danger" : "primary"}
            loading={processing}
            onClick={onConfirm}
          >
            {confirmLabel}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
