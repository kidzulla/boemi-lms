import { createFileRoute, redirect } from "@tanstack/react-router";

import { homeForRole } from "@/lib/auth";

/**
 * Link room dari guru (FR-17): belum login → guard `_authed` mengarahkan ke
 * `/login?next=/r/:code`; siswa → halaman info ujian; peran lain → beranda perannya.
 */
export const Route = createFileRoute("/_authed/r/$code")({
  beforeLoad: ({ context, params }) => {
    if (context.me.role === "student") {
      throw redirect({ to: "/siswa/ujian/$code", params: { code: params.code }, replace: true });
    }
    throw redirect({ to: homeForRole(context.me.role), replace: true });
  },
});
