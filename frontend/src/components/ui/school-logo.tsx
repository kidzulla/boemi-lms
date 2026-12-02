import { cn } from "@/lib/utils";

export interface SchoolLogoProps {
  name: string;
  logoUrl?: string | null;
  size?: "sm" | "md" | "lg";
  /** Skeleton netral selama branding dimuat. */
  loading?: boolean;
  className?: string;
}

const SIZE: Record<NonNullable<SchoolLogoProps["size"]>, string> = {
  sm: "size-8 text-xs",
  md: "size-10 text-sm",
  lg: "size-16 text-xl",
};

/** Inisial dua kata pertama nama sekolah ("SMP Nusantara 1" → "SN"). */
// eslint-disable-next-line react-refresh/only-export-components
export function schoolInitials(name: string): string {
  const words = name.trim().split(/\s+/).filter(Boolean);
  return words
    .slice(0, 2)
    .map((w) => w.charAt(0).toUpperCase())
    .join("");
}

/** Logo sekolah atau inisial di kotak `primary-600` (docs/DESIGN_SYSTEM.md 3.6). */
export function SchoolLogo({
  name,
  logoUrl,
  size = "md",
  loading = false,
  className,
}: SchoolLogoProps) {
  const base = cn(
    "flex shrink-0 items-center justify-center overflow-hidden rounded-md",
    SIZE[size],
    className,
  );
  if (loading) {
    return <div aria-hidden="true" className={cn(base, "animate-pulse bg-neutral-100")} />;
  }
  if (logoUrl) {
    return (
      <img
        src={logoUrl}
        alt={name ? `Logo ${name}` : "Logo sekolah"}
        className={cn(base, "object-contain bg-surface")}
      />
    );
  }
  return (
    <div
      role="img"
      aria-label={name ? `Inisial ${name}` : "Inisial sekolah"}
      className={cn(base, "bg-primary-600 font-semibold text-neutral-0")}
    >
      {schoolInitials(name) || "?"}
    </div>
  );
}
