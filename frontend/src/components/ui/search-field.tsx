import { Search } from "lucide-react";
import type { ComponentProps } from "react";

import { cn } from "@/lib/utils";

export interface SearchFieldProps extends Omit<ComponentProps<"input">, "type"> {
  /** Label untuk pembaca layar sekaligus placeholder, mis. "Cari kelas". */
  label: string;
}

/** Input pencarian kecil dengan ikon kaca pembesar dan `aria-label`. */
export function SearchField({ label, className, ...props }: SearchFieldProps) {
  return (
    <div className={cn("relative", className)}>
      <Search
        className="pointer-events-none absolute left-3 top-1/2 size-4 -translate-y-1/2 text-text-muted"
        aria-hidden="true"
      />
      <input
        type="search"
        aria-label={label}
        placeholder={label}
        className="h-10 w-full rounded-md border border-border bg-surface pl-9 pr-3 text-base text-text placeholder:text-text-muted"
        {...props}
      />
    </div>
  );
}
