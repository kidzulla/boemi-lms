import { useEffect, useState, type FormEvent } from "react";

import { ApiError, errorMessage } from "@/api/client";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { PasswordField } from "@/components/ui/password-field";

export interface ResetPasswordDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /** Akun yang direset; `null` menutup dialog. */
  account: { id: string; full_name: string; username: string } | null;
  /** Mengirim `POST …/reset-password`; lempar `ApiError` bila ditolak. */
  onSubmit: (id: string, password: string) => Promise<unknown>;
  /** Dipanggil setelah sukses (toast ditangani pemanggil). */
  onSuccess: (account: { id: string; full_name: string }) => void;
}

export const WEAK_PASSWORD_MESSAGE = "Password minimal 8 karakter.";
const MIN_PASSWORD = 8;

/** Dialog reset password guru/siswa (ADR-12): password baru diisi super admin. */
export function ResetPasswordDialog({
  open,
  onOpenChange,
  account,
  onSubmit,
  onSuccess,
}: ResetPasswordDialogProps) {
  const [password, setPassword] = useState("");
  const [error, setError] = useState<string | undefined>();
  const [formError, setFormError] = useState<string | undefined>();
  const [pending, setPending] = useState(false);

  useEffect(() => {
    if (open) {
      setPassword("");
      setError(undefined);
      setFormError(undefined);
    }
  }, [open, account?.id]);

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (!account) return;
    if ([...password].length < MIN_PASSWORD) {
      setError(WEAK_PASSWORD_MESSAGE);
      return;
    }
    setPending(true);
    setFormError(undefined);
    try {
      await onSubmit(account.id, password);
      onSuccess(account);
      onOpenChange(false);
    } catch (err) {
      if (err instanceof ApiError && err.code === "WEAK_PASSWORD") setError(WEAK_PASSWORD_MESSAGE);
      else setFormError(errorMessage(err));
    } finally {
      setPending(false);
    }
  };

  return (
    <Dialog
      open={open && account !== null}
      onOpenChange={(next) => (pending ? undefined : onOpenChange(next))}
    >
      <DialogContent size="sm">
        <form onSubmit={submit} noValidate className="flex flex-col gap-4">
          <DialogHeader>
            <DialogTitle>Reset password</DialogTitle>
            <DialogDescription>
              {account ? `${account.full_name} · ${account.username}` : ""}
            </DialogDescription>
          </DialogHeader>
          {formError ? (
            <p role="alert" className="rounded-md bg-danger-50 px-3 py-2 text-sm text-danger-600">
              {formError}
            </p>
          ) : null}
          <PasswordField
            id="reset-password"
            label="Password baru"
            value={password}
            onChange={(e) => {
              setPassword(e.target.value);
              setError(undefined);
            }}
            error={error}
            hint="Minimal 8 karakter."
            initiallyVisible
            autoComplete="new-password"
            autoFocus
          />
          <p className="text-sm text-text-muted">
            Sampaikan password baru langsung ke pengguna. Password lama langsung tidak berlaku.
          </p>
          <DialogFooter>
            <Button
              type="button"
              variant="secondary"
              disabled={pending}
              onClick={() => onOpenChange(false)}
            >
              Batal
            </Button>
            <Button type="submit" loading={pending}>
              Reset password
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
