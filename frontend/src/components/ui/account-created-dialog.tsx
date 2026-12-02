import { Check, Copy } from "lucide-react";
import { useEffect, useState } from "react";

import { Button } from "./button";
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from "./dialog";

export interface CreatedAccount {
  full_name: string;
  username: string;
  password: string;
  class_name?: string;
  nisn?: string;
}

export interface AccountCreatedDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  kind: "teacher" | "student" | "proctor";
  account: CreatedAccount;
  /** Guru: "Atur pengampu"; siswa: "Tambah siswa lain di {kelas}"; pengawas: "Selesai". */
  onPrimary: () => void;
  /** Guru: "Tambah guru lain"; siswa: "Selesai"; pengawas: "Tambah pengawas lain". */
  onSecondary: () => void;
}

const COPIED_MS = 2000;

/** Teks yang disalin ke papan klip oleh "Salin data login". */
// eslint-disable-next-line react-refresh/only-export-components
export function loginDataText(account: CreatedAccount): string {
  return `Nama: ${account.full_name}\nUsername: ${account.username}\nPassword: ${account.password}`;
}

/**
 * Data login sekali tampil setelah akun dibuat (ADR-12, docs/DESIGN_SYSTEM.md 5.1):
 * password dari state form klien, dua aksi lanjut sama lebar.
 */
export function AccountCreatedDialog({
  open,
  onOpenChange,
  kind,
  account,
  onPrimary,
  onSecondary,
}: AccountCreatedDialogProps) {
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    if (!copied) return;
    const t = window.setTimeout(() => setCopied(false), COPIED_MS);
    return () => window.clearTimeout(t);
  }, [copied]);

  useEffect(() => {
    if (!open) setCopied(false);
  }, [open]);

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(loginDataText(account));
      setCopied(true);
    } catch {
      // Papan klip tidak tersedia (HTTP tanpa izin): data tetap bisa disalin manual.
    }
  };

  const isStudent = kind === "student";
  const copyByKind = {
    teacher: { title: "Akun guru dibuat", secondary: "Tambah guru lain", primary: "Atur pengampu" },
    proctor: {
      title: "Akun pengawas dibuat",
      secondary: "Tambah pengawas lain",
      primary: "Selesai",
    },
    student: {
      title: "Akun siswa dibuat",
      secondary: "Selesai",
      primary: `Tambah siswa lain di ${account.class_name ?? ""}`,
    },
  }[kind];
  const lead = isStudent
    ? `Sampaikan data login ini ke ${account.full_name} atau wali kelas ${account.class_name ?? ""}.`
    : `Sampaikan data login ini langsung ke ${account.full_name}.`;

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{copyByKind.title}</DialogTitle>
          <DialogDescription>{lead}</DialogDescription>
        </DialogHeader>

        <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-2 rounded-md bg-surface-muted p-4 text-sm">
          <dt className="text-text-muted">Nama</dt>
          <dd className="font-medium text-text">{account.full_name}</dd>
          {kind === "proctor" ? (
            <>
              <dt className="text-text-muted">Peran</dt>
              <dd className="text-text">Pengawas</dd>
            </>
          ) : null}
          {isStudent ? (
            <>
              <dt className="text-text-muted">Kelas</dt>
              <dd className="text-text">{account.class_name}</dd>
              <dt className="text-text-muted">NISN</dt>
              {account.nisn ? (
                <dd className="font-mono text-text">{account.nisn}</dd>
              ) : (
                <dd className="text-text-muted">Belum diisi</dd>
              )}
            </>
          ) : null}
          <dt className="text-text-muted">Username</dt>
          <dd className="font-mono text-text">{account.username}</dd>
          <dt className="text-text-muted">Password</dt>
          <dd className="font-mono text-text">{account.password}</dd>
        </dl>

        <div className="flex flex-col gap-2">
          <Button
            type="button"
            variant="secondary"
            onClick={() => void copy()}
            className="self-start"
          >
            {copied ? <Check aria-hidden="true" /> : <Copy aria-hidden="true" />}
            {copied ? "Tersalin" : "Salin data login"}
          </Button>
          <p className="text-xs text-text-muted">
            Password hanya terlihat di sini. Setelah ditutup, password hanya bisa direset.
          </p>
        </div>

        {/* Dua aksi lanjut sama lebar; label panjang boleh membungkus di HP. */}
        <div className="grid grid-cols-2 gap-2">
          <Button
            type="button"
            variant="secondary"
            onClick={onSecondary}
            className="h-auto min-h-10 whitespace-normal py-2 text-center"
          >
            {copyByKind.secondary}
          </Button>
          <Button
            type="button"
            onClick={onPrimary}
            className="h-auto min-h-10 whitespace-normal py-2 text-center"
          >
            {copyByKind.primary}
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
