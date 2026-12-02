import * as DropdownMenu from "@radix-ui/react-dropdown-menu";
import { MoreVertical } from "lucide-react";
import type { ComponentType, SVGProps } from "react";

import { cn } from "@/lib/utils";

export interface RowAction {
  label: string;
  icon?: ComponentType<SVGProps<SVGSVGElement>>;
  onSelect: () => void;
  /** Aksi berbahaya: di bawah pemisah, warna danger. */
  danger?: boolean;
  disabled?: boolean;
}

export interface RowActionMenuProps {
  /** `aria-label` tombol pemicu, mis. "Aksi untuk 7A". */
  label: string;
  items: RowAction[];
  /** Buka ke atas (dua baris terbawah tabel). */
  openUpward?: boolean;
  /** Hanya Storybook/tes: paksa terbuka. */
  defaultOpen?: boolean;
}

/**
 * Menu aksi baris (ikon titik tiga) berbasis Radix DropdownMenu
 * (docs/DESIGN_SYSTEM.md 5.1): Esc/klik di luar menutup dan fokus kembali ke pemicu.
 */
export function RowActionMenu({
  label,
  items,
  openUpward = false,
  defaultOpen,
}: RowActionMenuProps) {
  const safe = items.filter((i) => !i.danger);
  const danger = items.filter((i) => i.danger);

  const renderItem = (item: RowAction) => {
    const Icon = item.icon;
    return (
      <DropdownMenu.Item
        key={item.label}
        disabled={item.disabled}
        onSelect={() => item.onSelect()}
        className={cn(
          "flex h-10 cursor-default select-none items-center gap-2 rounded-sm px-3 text-sm outline-none data-[disabled]:pointer-events-none data-[disabled]:opacity-50",
          item.danger
            ? "text-danger-600 data-[highlighted]:bg-danger-50"
            : "text-text data-[highlighted]:bg-primary-50 data-[highlighted]:text-primary-700",
        )}
      >
        {Icon ? <Icon className="size-4 shrink-0" aria-hidden="true" /> : null}
        {item.label}
      </DropdownMenu.Item>
    );
  };

  return (
    <DropdownMenu.Root defaultOpen={defaultOpen} modal={false}>
      <DropdownMenu.Trigger asChild>
        <button
          type="button"
          aria-label={label}
          aria-haspopup="menu"
          className="inline-flex size-10 items-center justify-center rounded-md text-text-muted hover:bg-surface-muted hover:text-text data-[state=open]:bg-surface-muted data-[state=open]:text-text"
        >
          <MoreVertical className="size-5" aria-hidden="true" />
        </button>
      </DropdownMenu.Trigger>
      <DropdownMenu.Portal>
        <DropdownMenu.Content
          side={openUpward ? "top" : "bottom"}
          align="end"
          sideOffset={4}
          className="z-50 min-w-44 rounded-md border border-border bg-surface p-1 shadow-card"
        >
          {safe.map(renderItem)}
          {danger.length > 0 ? (
            <>
              {safe.length > 0 ? <DropdownMenu.Separator className="my-1 h-px bg-border" /> : null}
              {danger.map(renderItem)}
            </>
          ) : null}
        </DropdownMenu.Content>
      </DropdownMenu.Portal>
    </DropdownMenu.Root>
  );
}
