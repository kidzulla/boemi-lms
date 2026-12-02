import { Link } from "@tanstack/react-router";

import { Button } from "@/components/ui/button";

/** `/akun-nonaktif` (FR-47): akun tidak bisa login, riwayat tetap tersimpan. */
export function InactiveAccountPage() {
  return (
    <main className="flex min-h-dvh items-center justify-center p-4">
      <section className="w-full max-w-sm rounded-lg bg-surface p-6 text-center shadow-card">
        <h1 className="text-xl font-semibold text-text">Akun nonaktif</h1>
        <p className="mt-2 text-base text-text-muted">
          Akun ini sudah dinonaktifkan. Hubungi super admin sekolah.
        </p>
        <Button asChild variant="secondary" className="mt-6 w-full">
          <Link to="/login">Ke halaman login</Link>
        </Button>
      </section>
    </main>
  );
}
