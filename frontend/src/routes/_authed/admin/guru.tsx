import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Link, createFileRoute, useNavigate } from "@tanstack/react-router";
import { KeyRound, Pencil, Plus, UserRoundCheck, UserRoundX } from "lucide-react";
import { useEffect, useMemo, useState } from "react";

import { ApiError, errorMessage, type TeacherItem } from "@/api/client";
import { DeactivateTeacherDialog } from "@/components/admin/DeactivateTeacherDialog";
import { PageHeader } from "@/components/admin/PageHeader";
import { ResetPasswordDialog } from "@/components/admin/ResetPasswordDialog";
import { TeacherFormDialog } from "@/components/admin/TeacherFormDialog";
import { AccountCreatedDialog, type CreatedAccount } from "@/components/ui/account-created-dialog";
import { Banner } from "@/components/ui/banner";
import { Button } from "@/components/ui/button";
import { DataTable, type DataTableColumn, type SortState } from "@/components/ui/data-table";
import { EmptyState } from "@/components/ui/empty-state";
import { FilterChips } from "@/components/ui/filter-chips";
import { Pagination } from "@/components/ui/pagination";
import { RowActionMenu, type RowAction } from "@/components/ui/row-action-menu";
import { SearchField } from "@/components/ui/search-field";
import { StatusBadge } from "@/components/ui/status-badge";
import { useToast } from "@/components/ui/toast";
import { firstName } from "@/lib/admin/format";
import {
  useActivateTeacher,
  useCreateTeacher,
  useDeactivateTeacher,
  useResetTeacherPassword,
  useUpdateTeacher,
} from "@/lib/admin/hooks";
import { adminKeys, teachersQueryOptions } from "@/lib/admin/queries";
import { useDebouncedValue } from "@/lib/admin/useDebouncedValue";
import { usePageTitle } from "@/lib/branding/BrandingProvider";

export const Route = createFileRoute("/_authed/admin/guru")({
  validateSearch: (search: Record<string, unknown>): { tambah?: "1" } => ({
    tambah: search.tambah === "1" || search.tambah === 1 ? "1" : undefined,
  }),
  component: TeachersPage,
});

type Filter = "active" | "inactive";
const PER_PAGE = 20;

function TeachersPage() {
  usePageTitle("Guru");
  const { toast } = useToast();
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const { tambah } = Route.useSearch();

  const [filter, setFilter] = useState<Filter>("active");
  const [search, setSearch] = useState("");
  const q = useDebouncedValue(search.trim());
  const [page, setPage] = useState(1);
  const [sort, setSort] = useState<SortState | undefined>({ key: "name", direction: "asc" });
  const [highlighted, setHighlighted] = useState<string | null>(null);
  const list = useQuery(
    teachersQueryOptions({ status: filter, q: q || undefined, page, per_page: PER_PAGE }),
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
  const [editing, setEditing] = useState<TeacherItem | null>(null);
  const [created, setCreated] = useState<{ teacher: TeacherItem; account: CreatedAccount } | null>(
    null,
  );
  const [nextStep, setNextStep] = useState<string | null>(null);
  const create = useCreateTeacher();
  const update = useUpdateTeacher();

  useEffect(() => {
    if (tambah === "1") {
      setEditing(null);
      setFormOpen(true);
      void navigate({ to: "/admin/guru", search: {}, replace: true });
    }
  }, [tambah, navigate]);

  const closeCreated = (goTo?: "pengampu" | "again") => {
    if (!created) return;
    const { teacher } = created;
    setCreated(null);
    toast({ title: `Akun ${teacher.full_name} dibuat`, variant: "success" });
    setHighlighted(teacher.id);
    setNextStep(teacher.full_name);
    if (goTo === "pengampu") void navigate({ to: "/admin/pengampu" });
    if (goTo === "again") {
      setEditing(null);
      setFormOpen(true);
    }
  };

  // --- reset password ---
  const [resetting, setResetting] = useState<TeacherItem | null>(null);
  const resetPassword = useResetTeacherPassword();

  // --- aktif / nonaktif ---
  const [deactivating, setDeactivating] = useState<TeacherItem | null>(null);
  const deactivate = useDeactivateTeacher();
  const activate = useActivateTeacher();

  const confirmDeactivate = (teacher: TeacherItem, closeRooms: boolean) => {
    deactivate.mutate(
      { id: teacher.id, body: { close_active_rooms: closeRooms } },
      {
        onSuccess: (res) => {
          setDeactivating(null);
          toast({
            title: `${teacher.full_name} dinonaktifkan`,
            description:
              res.closed_rooms > 0 ? `${res.closed_rooms} room aktif ditutup.` : undefined,
            variant: "success",
          });
        },
        onError: (err) => {
          if (err instanceof ApiError && err.code === "TEACHER_HAS_ACTIVE_ROOMS") {
            void queryClient.invalidateQueries({ queryKey: adminKeys.teacher(teacher.id) });
          } else {
            setDeactivating(null);
            toast({ title: errorMessage(err), variant: "error" });
          }
        },
      },
    );
  };

  const rowActions = (row: TeacherItem): RowAction[] => {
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
        label: "Aktifkan",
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

  const columns: DataTableColumn<TeacherItem>[] = [
    {
      key: "name",
      header: "Nama",
      width: "w-56",
      sortable: true,
      render: (r) => <span className="font-medium">{r.full_name}</span>,
    },
    {
      key: "username",
      header: "Username",
      width: "w-48",
      render: (r) => <span className="font-mono">{r.username}</span>,
    },
    {
      key: "teaching",
      header: "Mengampu",
      render: (r) =>
        r.teaching.length === 0 ? (
          <span className="text-text-muted">Belum mengampu</span>
        ) : (
          <span className="whitespace-normal">
            {r.teaching.map((t) => `${t.subject_name} · ${t.class_names.join(", ")}`).join("; ")}
          </span>
        ),
    },
    {
      key: "rooms",
      header: "Room aktif",
      width: "w-28",
      align: "right",
      render: (r) => r.active_rooms,
    },
    {
      key: "status",
      header: "Status",
      width: "w-32",
      render: (r) => <StatusBadge kind={r.status === "active" ? "active" : "inactive"} />,
    },
  ];

  return (
    <>
      <PageHeader
        title="Akun guru"
        description="Username dan password guru ditentukan di sini. Guru tidak bisa mengganti password sendiri."
        actions={
          <Button
            type="button"
            onClick={() => {
              setEditing(null);
              setFormOpen(true);
            }}
          >
            <Plus aria-hidden="true" />
            Tambah guru
          </Button>
        }
      />

      {nextStep ? (
        <Banner
          variant="info"
          title={`${firstName(nextStep)} belum bisa membuat room`}
          action={
            <Button asChild size="sm" variant="secondary">
              <Link to="/admin/pengampu">Atur pengampu</Link>
            </Button>
          }
        >
          Tetapkan mapel dan kelas yang dia ajar.
        </Banner>
      ) : null}

      <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
        <FilterChips<Filter>
          label="Filter status guru"
          value={filter}
          onChange={setFilter}
          options={[
            { value: "active", label: "Aktif", count: list.data?.count_active },
            { value: "inactive", label: "Nonaktif", count: list.data?.count_inactive },
          ]}
        />
        <SearchField
          label="Cari guru"
          value={search}
          onChange={(e) => setSearch(e.target.value)}
          className="sm:w-64"
        />
      </div>

      <DataTable<TeacherItem>
        caption="Daftar guru"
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
                ? "Guru tidak ditemukan"
                : filter === "inactive"
                  ? "Tidak ada guru nonaktif"
                  : "Belum ada akun guru"
            }
            description={
              !q && filter === "active"
                ? "Tambahkan guru pertama, lalu tetapkan mapel dan kelas yang dia ajar."
                : undefined
            }
            action={
              !q && filter === "active" ? (
                <Button type="button" onClick={() => setFormOpen(true)}>
                  <Plus aria-hidden="true" />
                  Tambah guru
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
        itemLabel={filter === "active" ? "guru aktif" : "guru nonaktif"}
        onPageChange={setPage}
      />

      <TeacherFormDialog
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
        onSuccess={(teacher, values) => {
          setFormOpen(false);
          if (editing) {
            toast({ title: `Akun ${teacher.full_name} disimpan`, variant: "success" });
            setHighlighted(teacher.id);
            setEditing(null);
          } else {
            setCreated({
              teacher,
              account: {
                full_name: teacher.full_name,
                username: teacher.username,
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
          kind="teacher"
          account={created.account}
          onPrimary={() => closeCreated("pengampu")}
          onSecondary={() => closeCreated("again")}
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
            description: "Sampaikan password baru langsung ke guru yang bersangkutan.",
            variant: "success",
          })
        }
      />

      <DeactivateTeacherDialog
        teacher={deactivating}
        onOpenChange={(open) => (open ? undefined : setDeactivating(null))}
        processing={deactivate.isPending}
        onConfirm={confirmDeactivate}
      />
    </>
  );
}
