import {
  BookOpen,
  Home,
  GraduationCap,
  LayoutDashboard,
  Plug,
  School,
  Server,
  Settings,
  ShieldCheck,
  UserRound,
  Users,
} from "lucide-react";
import type { ComponentType, SVGProps } from "react";

type Icon = ComponentType<SVGProps<SVGSVGElement>>;

export interface NavItem {
  label: string;
  to: string;
  icon: Icon;
  exact?: boolean;
  /** Belum tersedia: tampil disabled dengan tooltip. */
  disabledTitle?: string;
}

export interface NavGroup {
  label?: string;
  items: NavItem[];
}

export const ADMIN_NAV: NavGroup[] = [
  { items: [{ label: "Dashboard", to: "/admin", icon: LayoutDashboard, exact: true }] },
  {
    label: "Data sekolah",
    items: [
      { label: "Kelas", to: "/admin/kelas", icon: School },
      { label: "Mata pelajaran", to: "/admin/mapel", icon: BookOpen },
      { label: "Guru pengampu", to: "/admin/pengampu", icon: GraduationCap },
    ],
  },
  {
    label: "Akun",
    items: [
      { label: "Guru", to: "/admin/guru", icon: UserRound },
      { label: "Siswa", to: "/admin/siswa", icon: Users },
      { label: "Pengawas", to: "/admin/pengawas", icon: ShieldCheck },
    ],
  },
  {
    label: "Pengaturan",
    items: [
      { label: "Profil sekolah", to: "/admin/profil-sekolah", icon: Settings },
      { label: "Asisten AI", to: "/admin/asisten-ai", icon: Plug },
      { label: "Sistem", to: "/admin/sistem", icon: Server },
    ],
  },
];

/** Menu siswa (docs/DESIGN_SYSTEM.md 8): beranda dengan kolom Kode Ruang Ujian + riwayat (S7). */
export const STUDENT_NAV: NavGroup[] = [
  { items: [{ label: "Beranda", to: "/siswa", icon: Home, exact: true }] },
];
