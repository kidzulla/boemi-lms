import { useState } from "react";

import { errorMessage } from "@/api/client";
import { Banner } from "@/components/ui/banner";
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
import { fieldErrors } from "@/lib/admin/errors";

export interface ChangeKeyDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /**
   * Menguji key baru dengan penyedia, endpoint, dan model tersimpan lalu
   * menyimpannya. Melempar `ApiError` bila uji atau simpan gagal.
   */
  onSubmit: (apiKey: string) => Promise<void>;
}

/**
 * Ganti API key (FR-78): isi seluruh key baru, uji, dan simpan dalam satu
 * langkah. Key lama tetap dipakai sampai key baru lolos uji koneksi.
 */
export function ChangeKeyDialog({ open, onOpenChange, onSubmit }: ChangeKeyDialogProps) {
  const [apiKey, setApiKey] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [fieldError, setFieldError] = useState<string | undefined>();

  const close = (next: boolean) => {
    if (busy) return;
    if (!next) {
      setApiKey("");
      setError(null);
      setFieldError(undefined);
    }
    onOpenChange(next);
  };

  const submit = async () => {
    setBusy(true);
    setError(null);
    setFieldError(undefined);
    try {
      await onSubmit(apiKey.trim());
      setApiKey("");
      onOpenChange(false);
    } catch (err) {
      const fields = fieldErrors(err);
      if (fields.api_key) setFieldError(fields.api_key);
      else setError(errorMessage(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Dialog open={open} onOpenChange={close}>
      <DialogContent hideClose={busy}>
        <DialogHeader>
          <DialogTitle>Ganti API key</DialogTitle>
          <DialogDescription>
            Isi seluruh key baru. Key lama tetap dipakai sampai key baru lolos uji koneksi dan
            disimpan.
          </DialogDescription>
        </DialogHeader>
        <form
          className="flex flex-col gap-4"
          onSubmit={(e) => {
            e.preventDefault();
            // The dialog is rendered in a portal but still bubbles through
            // React to the configuration form it was opened from.
            e.stopPropagation();
            void submit();
          }}
        >
          <PasswordField
            id="ai-new-key"
            label="API key"
            value={apiKey}
            onChange={(e) => setApiKey(e.target.value)}
            error={fieldError}
            disabled={busy}
            autoComplete="off"
            spellCheck={false}
          />
          {error ? <Banner variant="danger">{error}</Banner> : null}
          <DialogFooter>
            <Button type="button" variant="secondary" disabled={busy} onClick={() => close(false)}>
              Batal
            </Button>
            <Button type="submit" loading={busy} disabled={apiKey.trim() === ""}>
              Uji dan simpan
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
