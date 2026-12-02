import { useQuery } from "@tanstack/react-query";
import { createFileRoute } from "@tanstack/react-router";
import { KeyRound, Pencil, Plus, UserRoundCheck, UserRoundX } from "lucide-react";
import { useEffect, useMemo, useState } from "react";

import { errorMessage, type ProctorItem } from "@/api/client";
import { PageHeader } from "@/components/admin/PageHeader";
import { ProctorFormDialog } from "@/components/admin/ProctorFormDialog";
import { ResetPasswordDialog } from "@/components/admin/ResetPasswordDialog";
import { AccountCreatedDialog, type CreatedAccount } from "@/components/ui/account-created-dialog";
import { Button } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { DataTable, type DataTableColumn, type SortState } from "@/components/ui/data-table";
import { EmptyState } from "@/components/ui/empty-state";
import { FilterChips } from "@/components/ui/filter-chips";
import { Pagination } from "@/components/ui/pagination";
import { RowActionMenu, type RowAction } from "@/components/ui/row-action-menu";
import { SearchField } from "@/components/ui/search-field";
import { StatusBadge } from "@/components/ui/status-badge";
import { useToast } from "@/components/ui/toast";
import { formatLastLogin } from "@/lib/admin/format";
import {
  useActivateProctor,
  useCreateProctor,
  useDeactivateProctor,
  useResetProctorPassword,
  useUpdateProctor,
} from "@/lib/admin/hooks";
import { proctorsQueryOptions } from "@/lib/admin/queries";
import { useDebouncedValue } from "@/lib/admin/useDebouncedValue";
import { usePageTitle } from "@/lib/branding/BrandingProvider";

/** Akun pengawas (S10, FR-54; desain S1–S5): pola halaman Guru tanpa pengampu. */
export const Route = createFileRoute("/_authed/admin/pengawas")({
  component: ProctorsPage,
});

type Filter = "active" | "inactive";
const PER_PAGE = 20;

function ProctorsPage() {
  usePageTitle("Pengawas");
  const { toast } = useToast();

  const [filter, setFilter] = useState<Filter>("active");
  const [search, setSearch] = useState("");
  const q = useDebouncedValue(search.trim());
  const [page, setPage] = useState(1);
  const [sort, setSort] = useState<SortState | undefined>({ key: "name", direction: "asc" });
  const [highlighted, setHighlighted] = useState<string | null>(null);
  const list = useQuery(
    proctorsQueryOptions({ status: filter, q: q || undefined, page, per_page: PER_PAGE }),
  );
  const rows = useMemo(() => {
    const items = [...(list.data?.items ?? [])];
    if (sort?.key === "name") {
      items.sort(
        (a, b) =>
          a.full_name.localeCompare(b.full_name, "id") * (sort.direction === "asc" ? 1 : -1),
      );
    }
    return items;
  }, [list.data, sort]);
  useEffect(() => setPage(1), [filter, q]);

  // --- tambah / ubah ---
  const [formOpen, setFormOpen] = useState(false);
  const [editing, setEditing] = useState<ProctorItem | null>(null);
  const [created, setCreated] = useState<{ proctor: ProctorItem; account: CreatedAccount } | null>(
    null,
  );
  const create = useCreateProctor();
  const update = useUpdateProctor();

  const openAdd = () => {
    setEditing(null);
    setFormOpen(true);
  };

  const closeCreated = (again = false) => {
    if (!created) return;
    const { proctor } = created;
    setCreated(null);
    toast({ title: `Akun pengawas ${proctor.full_name} dibuat`, variant: "success" });
    setHighlighted(proctor.id);
    if (again) openAdd();
  };

  // --- reset password ---
  const [resetting, setResetting] = useState<ProctorItem | null>(null);
  const resetPassword = useResetProctorPassword();

  // --- aktif / nonaktif ---
  const [deactivating, setDeactivating] = useState<ProctorItem | null>(null);
  const deactivate = useDeactivateProctor();
  const activate = useActivateProctor();

  const confirmDeactivate = () => {
    if (!deactivating) return;
    const proctor = deactivating;
    deactivate.mutate(proctor.id, {
      onSuccess: () => {
        setDeactivating(null);
        toast({ title: `${proctor.full_name} dinonaktifkan`, variant: "success" });
      },
      onError: (err) => {
        setDeactivating(null);
        toast({ title: errorMessage(err), variant: "error" });
      },
    });
  };

  const rowActions = (row: ProctorItem): RowAction[] => {
    const items: RowAction[] = [
      {
        label: "Ubah",
        icon: Pencil,
        onSelect: () => {
          setEditing(row);
          setFormOpen(true);
        },
      },
      { label: "Reset password", icon: KeyRound, onSelect: () => setResetting(row) },
    ];
    if (row.status === "active") {
      items.push({
        label: "Nonaktifkan",
        icon: UserRoundX,
        danger: true,
        onSelect: () => setDeactivating(row),
      });
    } else {
      items.push({
        label: "Aktifkan kembali",
        icon: UserRoundCheck,
        onSelect: () =>
          activate.mutate(row.id, {
            onSuccess: () => toast({ title: `${row.full_name} diaktifkan`, variant: "success" }),
            onError: (err) => toast({ title: errorMessage(err), variant: "error" }),
          }),
      });
    }
    return items;
  };

  const columns: DataTableColumn<ProctorItem>[] = [
    {
      key: "name",
      header: "Nama",
      sortable: true,
      render: (r) => <span className="font-medium">{r.full_name}</span>,
    },
    {
      key: "username",
      header: "Username",
      width: "w-56",
      render: (r) => <span className="font-mono">{r.username}</span>,
    },
    {
      key: "last_login",
      header: "Login terakhir",
      width: "w-48",
      render: (r) => (
        <span className={r.last_login_at ? undefined : "text-text-muted"}>
          {formatLastLogin(r.last_login_at)}
        </span>
      ),
    },
    {
      key: "status",
      header: "Status",
      width: "w-32",
      render: (r) => <StatusBadge kind={r.status === "active" ? "active" : "inactive"} />,
    },
  ];

  const noData = !q && filter === "active";

  return (
    <>
      <PageHeader
        title="Akun pengawas"
        description="Untuk staf yang mengawasi ujian tapi bukan guru. Username dan password ditentukan di sini. Pengawas hanya memantau ujian lewat Room ID, tanpa melihat nilai. Guru yang bertugas mengawasi tidak perlu akun ini."
        actions={
          <Button type="button" onClick={openAdd}>
            <Plus aria-hidden="true" />
            Tambah pengawas
          </Button>
        }
      />

      <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
        <FilterChips<Filter>
          label="Filter status pengawas"
          value={filter}
          onChange={setFilter}
          options={[
            { value: "active", label: "Aktif", count: list.data?.count_active },
            { value: "inactive", label: "Nonaktif", count: list.data?.count_inactive },
          ]}
        />
        <SearchField
          label="Cari pengawas"
          value={search}
          onChange={(e) => setSearch(e.target.value)}
          className="sm:w-64"
        />
      </div>

      <DataTable<ProctorItem>
        caption="Daftar pengawas"
        columns={columns}
        rows={rows}
        rowKey={(r) => r.id}
        loading={list.isPending}
        highlightedRowKey={highlighted}
        sort={sort}
        onSortChange={setSort}
        empty={
          <EmptyState
            title={
              q
                ? "Tidak ada pengawas yang cocok"
                : filter === "inactive"
                  ? "Tidak ada pengawas nonaktif"
                  : "Belum ada akun pengawas"
            }
            description={q ? "Ubah filter atau kata pencarian." : undefined}
            action={
              noData ? (
                <Button type="button" onClick={openAdd}>
                  <Plus aria-hidden="true" />
                  Tambah pengawas
                </Button>
              ) : undefined
            }
          />
        }
        actions={(row, _i, openUpward) => (
          <RowActionMenu
            label={`Aksi untuk ${row.full_name}`}
            items={rowActions(row)}
            openUpward={openUpward}
          />
        )}
      />
      <Pagination
        page={page}
        perPage={PER_PAGE}
        total={list.data?.meta.total ?? 0}
        itemLabel={filter === "active" ? "pengawas aktif" : "pengawas nonaktif"}
        onPageChange={setPage}
      />

      <ProctorFormDialog
        open={formOpen}
        onOpenChange={setFormOpen}
        editing={editing}
        onSubmit={(values) =>
          editing
            ? update.mutateAsync({
                id: editing.id,
                body: { full_name: values.full_name, username: values.username },
              })
            : create.mutateAsync(values)
        }
        onSuccess={(proctor, values) => {
          setFormOpen(false);
          if (editing) {
            toast({ title: `Akun ${proctor.full_name} disimpan`, variant: "success" });
            setHighlighted(proctor.id);
            setEditing(null);
          } else {
            setCreated({
              proctor,
              account: {
                full_name: proctor.full_name,
                username: proctor.username,
                password: values.password,
              },
            });
          }
        }}
      />

      {created ? (
        <AccountCreatedDialog
          open
          onOpenChange={(open) => (open ? undefined : closeCreated())}
          kind="proctor"
          account={created.account}
          onPrimary={() => closeCreated()}
          onSecondary={() => closeCreated(true)}
        />
      ) : null}

      <ResetPasswordDialog
        open={resetting !== null}
        onOpenChange={(open) => (open ? undefined : setResetting(null))}
        account={resetting}
        onSubmit={(id, password) => resetPassword.mutateAsync({ id, body: { password } })}
        onSuccess={(account) =>
          toast({
            title: `Password ${account.full_name} sudah diganti`,
            description: "Sampaikan password baru langsung ke pengawas yang bersangkutan.",
            variant: "success",
          })
        }
      />

      <ConfirmDialog
        open={deactivating !== null}
        onOpenChange={(open) => (open ? undefined : setDeactivating(null))}
        title={`Nonaktifkan ${deactivating?.full_name ?? ""}?`}
        description="Pengawas ini tidak bisa login lagi, dan dashboard pengawas yang sedang terbuka langsung berhenti. Ujian yang sedang berjalan tidak terpengaruh. Akun bisa diaktifkan kembali kapan saja."
        confirmLabel="Nonaktifkan"
        destructive
        processing={deactivate.isPending}
        onConfirm={confirmDeactivate}
      />
    </>
  );
}
