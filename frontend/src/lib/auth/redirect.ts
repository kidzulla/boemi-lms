import type { Role } from "@/api/client";

/** Halaman awal per peran (docs/TRD.md 17). */
export function homeForRole(role: Role): string {
  switch (role) {
    case "super_admin":
      return "/admin";
    case "teacher":
      return "/guru/room";
    case "student":
      return "/siswa";
    case "proctor":
      return "/pengawas";
  }
}

/**
 * Tujuan setelah login: `?next=` hanya dipakai bila berupa path internal
 * (mencegah open redirect), selain itu halaman awal peran.
 */
export function afterLoginTarget(role: Role, next: string | undefined): string {
  if (next && next.startsWith("/") && !next.startsWith("//") && !next.startsWith("/\\")) {
    return next;
  }
  return homeForRole(role);
}

export const ROLE_LABEL: Record<Role, string> = {
  super_admin: "Super admin",
  teacher: "Guru",
  student: "Siswa",
  proctor: "Pengawas",
};
