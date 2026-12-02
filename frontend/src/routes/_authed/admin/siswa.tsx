import { useQuery } from "@tanstack/react-query";
import { createFileRoute, useNavigate } from "@tanstack/react-router";
import { KeyRound, Pencil, Plus, UserRoundCheck, UserRoundX } from "lucide-react";
import { useEffect, useMemo, useState } from "react";

import { errorMessage, type StudentItem } from "@/api/client";
import { PageHeader } from "@/components/admin/PageHeader";
import { ResetPasswordDialog } from "@/components/admin/ResetPasswordDialog";
import { StudentFormDialog } from "@/components/admin/StudentFormDialog";
import { AccountCreatedDialog, type CreatedAccount } from "@/components/ui/account-created-dialog";
import { Button } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { DataTable, type DataTableColumn, type SortState } from "@/components/ui/data-table";
import { EmptyState } from "@/components/ui/empty-state";
import { FilterChips } from "@/components/ui/filter-chips";
import { Pagination } from "@/components/ui/pagination";
import { RowActionMenu, type RowAction } from "@/components/ui/row-action-menu";
import { SearchField } from "@/components/ui/search-field";
import { Select } from "@/components/ui/select";
import { StatusBadge } from "@/components/ui/status-badge";
import { useToast } from "@/components/ui/toast";
import {
  useActivateStudent,
  useCreateStudent,
  useDeactivateStudent,
  useResetStudentPassword,
  useUpdateStudent,
} from "@/lib/admin/hooks";
import { classesQueryOptions, studentsQueryOptions } from "@/lib/admin/queries";
import { useDebouncedValue } from "@/lib/admin/useDebouncedValue";
import { usePageTitle } from "@/lib/branding/BrandingProvider";

export const Route = createFileRoute("/_authed/admin/siswa")({
  validateSearch: (search: Record<string, unknown>): { kelas?: string; tambah?: "1" } => ({
    kelas: typeof search.kelas === "string" && search.kelas !== "" ? search.kelas : undefined,
    tambah: search.tambah === "1" || search.tambah === 1 ? "1" : undefined,
  }),
  component: StudentsPage,
});

type Filter = "active" | "inactive";
const PER_PAGE = 20;
const ALL_CLASSES = "__all__";

function StudentsPage() {
  usePageTitle("Siswa");
  const { toast } = useToast();
  const navigate = useNavigate();
  const { kelas, tambah } = Route.useSearch();

  const classes = useQuery(classesQueryOptions({ status: "active", per_page: 100 }));
  const classItems = classes.data?.items ?? [];
  const classOptions = classItems.map((c) => ({
    value: c.id,
    label: `${c.name} · ${c.academic_year}`,
  }));
  const classById = (id: string | undefined) => classItems.find((c) => c.id === id);

  // Filter kelas: dari ?kelas=, default kelas pertama bila ada.
  const classFilter = kelas ?? classItems[0]?.id ?? undefined;
  const classFilterValid =
    classFilter && classItems.some((c) => c.id === classFilter) ? classFilter : undefined;
  useEffect(() => {
    if (classes.isSuccess && !kelas && classItems[0]) {
      void navigate({
        to: "/admin/siswa",
        search: (prev) => ({ ...prev, kelas: classItems[0]?.id }),
        replace: true,
      });
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [classes.isSuccess, kelas]);

  const setClassFilter = (value: string) =>
    void navigate({
      to: "/admin/siswa",
      search: (prev) => ({ ...prev, kelas: value === ALL_CLASSES ? undefined : value }),
      replace: true,
    });

  const [filter, setFilter] = useState<Filter>("active");
  const [search, setSearch] = useState("");
  const q = useDebouncedValue(search.trim());
  const [page, setPage] = useState(1);
  const [sort, setSort] = useState<SortState | undefined>({ key: "name", direction: "asc" });
  const [highlighted, setHighlighted] = useState<string | null>(null);
  const list = useQuery({
    ...studentsQueryOptions({
      status: filter,
      q: q || undefined,
      class_id: classFilterValid,
      page,
      per_page: PER_PAGE,
    }),
    enabled: classes.isSuccess,
  });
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
  useEffect(() => setPage(1), [filter, q, classFilterValid]);

  // --- tambah / ubah ---
  const [formOpen, setFormOpen] = useState(false);
  const [editing, setEditing] = useState<StudentItem | null>(null);
  const [formClassId, setFormClassId] = useState<string | undefined>();
  const [created, setCreated] = useState<{ student: StudentItem; account: CreatedAccount } | null>(
    null,
  );
  const create = useCreateStudent();
  const update = useUpdateStudent();

  const openCreate = (classId?: string) => {
    setEditing(null);
    setFormClassId(classId ?? classFilterValid ?? classItems[0]?.id);
    setFormOpen(true);
  };

  useEffect(() => {
    if (tambah === "1" && classes.isSuccess) {
      openCreate(kelas);
      void navigate({
        to: "/admin/siswa",
        search: (prev) => ({ ...prev, tambah: undefined }),
        replace: true,
      });
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [tambah, classes.isSuccess]);

  const closeCreated = (again: boolean) => {
    if (!created) return;
    const { student } = created;
    setCreated(null);
    toast({ title: `Akun ${student.full_name} dibuat`, variant: "success" });
    setHighlighted(student.id);
    if (again) openCreate(student.class_id);
  };

  // --- reset password / status ---
  const [resetting, setResetting] = useState<StudentItem | null>(null);
  const resetPassword = useResetStudentPassword();
  const [deactivating, setDeactivating] = useState<StudentItem | null>(null);
  const deactivate = useDeactivateStudent();
  const activate = useActivateStudent();

  const rowActions = (row: StudentItem): RowAction[] => {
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

  const columns: DataTableColumn<StudentItem>[] = [
    {
      key: "name",
      header: "Nama",
      sortable: true,
      render: (r) => <span className="font-medium">{r.full_name}</span>,
    },
    {
      key: "nisn",
      header: "NISN",
      width: "w-32",
      render: (r) =>
        r.nisn ? (
          <span className="font-mono">{r.nisn}</span>
        ) : (
          <span className="text-text-muted">Belum diisi</span>
        ),
    },
    { key: "class", header: "Kelas", width: "w-28", render: (r) => r.class_name },
    {
      key: "username",
      header: "Username",
      width: "w-56",
      render: (r) => <span className="font-mono">{r.username}</span>,
    },
    {
      key: "status",
      header: "Status",
      width: "w-32",
      render: (r) => <StatusBadge kind={r.status === "active" ? "active" : "inactive"} />,
    },
  ];

  const filterClassName = classById(classFilterValid)?.name;
  const itemLabel = `${filter === "active" ? "siswa aktif" : "siswa nonaktif"}${filterClassName ? ` di ${filterClassName}` : ""}`;

  return (
    <>
      <PageHeader
        title="Akun siswa"
        description="Akun nonaktif tidak bisa login, tetapi riwayat ujian dan nilainya tetap tersimpan."
        actions={
          <Button type="button" onClick={() => openCreate()}>
            <Plus aria-hidden="true" />
            Tambah siswa
          </Button>
        }
      />

      <div className="flex flex-col gap-3 lg:flex-row lg:items-end lg:justify-between">
        <div className="flex flex-col gap-3 sm:flex-row sm:items-end">
          <Select
            id="student-class-filter"
            label="Kelas"
            value={classFilterValid ?? ALL_CLASSES}
            onValueChange={setClassFilter}
            options={[{ value: ALL_CLASSES, label: "Semua kelas" }, ...classOptions]}
            disabled={classes.isPending}
            className="sm:w-56"
          />
          <FilterChips<Filter>
            label="Filter status siswa"
            value={filter}
            onChange={setFilter}
            options={[
              { value: "active", label: "Aktif", count: list.data?.count_active },
              { value: "inactive", label: "Nonaktif", count: list.data?.count_inactive },
            ]}
          />
        </div>
        <SearchField
          label="Cari siswa"
          value={search}
          onChange={(e) => setSearch(e.target.value)}
          className="lg:w-64"
        />
      </div>

      <DataTable<StudentItem>
        caption="Daftar siswa"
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
                ? "Siswa tidak ditemukan"
                : filter === "inactive"
                  ? "Tidak ada siswa nonaktif"
                  : "Belum ada akun siswa"
            }
            description={
              !q && filter === "active"
                ? filterClassName
                  ? `Belum ada siswa aktif di ${filterClassName}.`
                  : "Tambahkan siswa dengan nama, NISN, kelas, username, dan password."
                : undefined
            }
            action={
              !q && filter === "active" ? (
                <Button type="button" onClick={() => openCreate()}>
                  <Plus aria-hidden="true" />
                  Tambah siswa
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
        itemLabel={itemLabel}
        onPageChange={setPage}
      />

      <p className="text-sm text-text-muted">
        Pindah kelas lewat Ubah. Hasil ujian lama tetap tercatat dengan kelas saat siswa
        mengerjakan.
      </p>

      <StudentFormDialog
        open={formOpen}
        onOpenChange={setFormOpen}
        classes={classOptions}
        defaultClassId={formClassId}
        editing={editing}
        onCreateClass={() => void navigate({ to: "/admin/kelas" })}
        onSubmit={(values) =>
          editing
            ? update.mutateAsync({
                id: editing.id,
                body: {
                  full_name: values.full_name,
                  nisn: values.nisn,
                  class_id: values.class_id,
                  username: values.username,
                },
              })
            : create.mutateAsync({ ...values, nisn: values.nisn || null })
        }
        onSuccess={(student, values) => {
          setFormOpen(false);
          if (editing) {
            toast({ title: `Akun ${student.full_name} disimpan`, variant: "success" });
            setHighlighted(student.id);
            setEditing(null);
          } else {
            setCreated({
              student,
              account: {
                full_name: student.full_name,
                username: student.username,
                password: values.password,
                class_name: student.class_name,
                nisn: student.nisn ?? undefined,
              },
            });
          }
        }}
      />

      {created ? (
        <AccountCreatedDialog
          open
          onOpenChange={(open) => (open ? undefined : closeCreated(false))}
          kind="student"
          account={created.account}
          onPrimary={() => closeCreated(true)}
          onSecondary={() => closeCreated(false)}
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
            description: "Sampaikan password baru langsung ke siswa atau wali kelas.",
            variant: "success",
          })
        }
      />

      <ConfirmDialog
        open={deactivating !== null}
        onOpenChange={(open) => (open ? undefined : setDeactivating(null))}
        title={`Nonaktifkan ${deactivating?.full_name ?? ""}?`}
        description="Akun tidak bisa login, riwayat dan nilai tetap tersimpan."
        confirmLabel="Nonaktifkan"
        destructive
        processing={deactivate.isPending}
        onConfirm={() => {
          if (!deactivating) return;
          const target = deactivating;
          deactivate.mutate(target.id, {
            onSuccess: () => {
              setDeactivating(null);
              toast({ title: `${target.full_name} dinonaktifkan`, variant: "success" });
            },
            onError: (err) => toast({ title: errorMessage(err), variant: "error" }),
          });
        }}
      />
    </>
  );
}
