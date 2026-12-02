import { CheckCircle2, Info, OctagonAlert, TriangleAlert } from "lucide-react";
import type { ReactNode } from "react";

import { cn } from "@/lib/utils";

export interface BannerProps {
  variant: "info" | "warning" | "success" | "danger";
  /** Judul tebal opsional di atas isi. */
  title?: ReactNode;
  children: ReactNode;
  action?: ReactNode;
  className?: string;
}

const VARIANT: Record<
  BannerProps["variant"],
  { icon: typeof Info; role: "alert" | "status"; className: string }
> = {
  info: {
    icon: Info,
    role: "status",
    className: "border-primary-100 bg-primary-50 text-primary-700",
  },
  warning: {
    icon: TriangleAlert,
    role: "alert",
    className: "border-warning-600/30 bg-warning-50 text-warning-600",
  },
  success: {
    icon: CheckCircle2,
    role: "status",
    className: "border-success-600/30 bg-success-50 text-success-600",
  },
  danger: {
    icon: OctagonAlert,
    role: "alert",
    className: "border-danger-600/30 bg-danger-50 text-danger-600",
  },
};

/**
 * Pesan sebaris dengan ikon + teks (ajakan "Atur pengampu", peringatan IN_USE,
 * room siap diaktifkan, gambar ditolak, dsb.): info, peringatan, sukses, bahaya.
 */
export function Banner({ variant, title, children, action, className }: BannerProps) {
  const meta = VARIANT[variant];
  const Icon = meta.icon;
  return (
    <div
      role={meta.role}
      className={cn(
        "flex flex-col gap-3 rounded-md border p-3 text-sm sm:flex-row sm:items-center",
        meta.className,
        className,
      )}
    >
      <div className="flex min-w-0 flex-1 items-start gap-2">
        <Icon className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
        <div className="flex min-w-0 flex-col gap-0.5">
          {title ? <p className="font-medium">{title}</p> : null}
          <div className={cn(title && "text-text")}>{children}</div>
        </div>
      </div>
      {action ? <div className="shrink-0 sm:ml-auto">{action}</div> : null}
    </div>
  );
}
