import { useQuery } from "@tanstack/react-query";
import { Link, createFileRoute } from "@tanstack/react-router";
import { Archive, ArchiveRestore, Pencil, Plus, Trash2 } from "lucide-react";
import { useEffect, useMemo, useRef, useState, type FormEvent } from "react";

import { ApiError, errorMessage, type ClassItem } from "@/api/client";
import { PageHeader } from "@/components/admin/PageHeader";
import { Banner } from "@/components/ui/banner";
import { Button } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { DataTable, type DataTableColumn, type SortState } from "@/components/ui/data-table";
import {
  Dialog,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { EmptyState } from "@/components/ui/empty-state";
import { FilterChips } from "@/components/ui/filter-chips";
import { Pagination } from "@/components/ui/pagination";
import { RowActionMenu, type RowAction } from "@/components/ui/row-action-menu";
import { SearchField } from "@/components/ui/search-field";
import { Select } from "@/components/ui/select";
import { StatusBadge } from "@/components/ui/status-badge";
import { TextField } from "@/components/ui/text-field";
import { useToast } from "@/components/ui/toast";
import { fieldErrors } from "@/lib/admin/errors";
import { academicYears } from "@/lib/admin/format";
import {
  useArchiveClass,
  useCreateClass,
  useDeleteClass,
  useRestoreClass,
  useUpdateClass,
} from "@/lib/admin/hooks";
import { classesQueryOptions } from "@/lib/admin/queries";
import { useDebouncedValue } from "@/lib/admin/useDebouncedValue";
import { usePageTitle } from "@/lib/branding/BrandingProvider";

export const Route = createFileRoute("/_authed/admin/kelas")({
  component: ClassesPage,
});

type Filter = "active" | "archived";
const PER_PAGE = 20;

interface ArchiveHit {
  id: string;
  name: string;
  year: string;
}

function ClassesPage() {
  usePageTitle("Kelas");
  const { toast } = useToast();
  const years = useMemo(() => academicYears(), []);
  const yearOptions = [
    { value: years.current, label: years.current },
    { value: years.next, label: years.next },
  ];

  // --- daftar ---
  const [filter, setFilter] = useState<Filter>("active");
  const [search, setSearch] = useState("");
  const q = useDebouncedValue(search.trim());
  const [page, setPage] = useState(1);
  const [sort, setSort] = useState<SortState | undefined>({ key: "name", direction: "asc" });
  const [highlighted, setHighlighted] = useState<string | null>(null);
  const list = useQuery(
    classesQueryOptions({ status: filter, q: q || undefined, page, per_page: PER_PAGE }),
  );
  const rows = useMemo(() => {
    const items = [...(list.data?.items ?? [])];
    if (sort?.key === "name") {
      items.sort(
        (a, b) => a.name.localeCompare(b.name, "id") * (sort.direction === "asc" ? 1 : -1),
      );
    }
    return items;
  }, [list.data, sort]);

  useEffect(() => setPage(1), [filter, q]);

  // --- form tambah ---
  const nameRef = useRef<HTMLInputElement>(null);
  const [name, setName] = useState("");
  const [year, setYear] = useState(years.current);
  const [nameError, setNameError] = useState<string | undefined>();
  const [formError, setFormError] = useState<string | undefined>();
  const [archiveHit, setArchiveHit] = useState<ArchiveHit | null>(null);
  const [nextStep, setNextStep] = useState<string | null>(null);
  const create = useCreateClass();
  const restore = useRestoreClass();

  const submitCreate = (e: FormEvent) => {
    e.preventDefault();
    const trimmed = name.trim();
    if (trimmed === "") {
      setNameError("Wajib diisi");
      nameRef.current?.focus();
      return;
    }
    setNameError(undefined);
    setFormError(undefined);
    setArchiveHit(null);
    create.mutate(
      { name: trimmed, academic_year: year },
      {
        onSuccess: (created) => {
          toast({ title: `Kelas ${created.name} ditambahkan`, variant: "success" });
          setHighlighted(created.id);
          setNextStep(created.name);
          setName("");
          setFilter("active");
          nameRef.current?.focus();
        },
        onError: (err) => {
          if (err instanceof ApiError && err.code === "NAME_IN_ARCHIVE" && err.archivedId) {
            setArchiveHit({ id: err.archivedId, name: trimmed, year });
          } else if (err instanceof ApiError && err.code === "VALIDATION_ERROR") {
            const fe = fieldErrors(err);
            setNameError(fe.name ?? fe.academic_year ?? err.message);
            nameRef.current?.focus();
          } else {
            setFormError(errorMessage(err));
          }
        },
      },
    );
  };

  const restoreFromArchive = (hit: ArchiveHit) => {
    restore.mutate(hit.id, {
      onSuccess: (restored) => {
        toast({ title: `Kelas ${restored.name} dipulihkan`, variant: "success" });
        setArchiveHit(null);
        setName("");
        setHighlighted(restored.id);
        setFilter("active");
      },
      onError: (err) => setFormError(errorMessage(err)),
    });
  };

  // --- aksi baris ---
  const [editing, setEditing] = useState<ClassItem | null>(null);
  const [archiving, setArchiving] = useState<ClassItem | null>(null);
  const [deleting, setDeleting] = useState<ClassItem | null>(null);
  const [deleteInUse, setDeleteInUse] = useState(false);
  const archive = useArchiveClass();
  const remove = useDeleteClass();

  const rowActions = (row: ClassItem): RowAction[] => {
    const items: RowAction[] = [{ label: "Ubah", icon: Pencil, onSelect: () => setEditing(row) }];
    if (row.archived_at) {
      items.push({
        label: "Pulihkan",
        icon: ArchiveRestore,
        onSelect: () =>
          restore.mutate(row.id, {
            onSuccess: () => toast({ title: `Kelas ${row.name} dipulihkan`, variant: "success" }),
            onError: (err) => toast({ title: errorMessage(err), variant: "error" }),
          }),
      });
    } else {
      items.push({ label: "Arsipkan", icon: Archive, onSelect: () => setArchiving(row) });
      if (row.in_use === false) {
        items.push({
          label: "Hapus",
          icon: Trash2,
          danger: true,
          onSelect: () => {
            setDeleteInUse(false);
            setDeleting(row);
          },
        });
      }
    }
    return items;
  };

  const confirmArchive = () => {
    if (!archiving) return;
    const target = archiving;
    archive.mutate(target.id, {
      onSuccess: () => {
        toast({ title: `Kelas ${target.name} diarsipkan`, variant: "success" });
        setArchiving(null);
      },
      onError: (err) => toast({ title: errorMessage(err), variant: "error" }),
    });
  };

  const confirmDelete = () => {
    if (!deleting) return;
    const target = deleting;
    if (deleteInUse) {
      archive.mutate(target.id, {
        onSuccess: () => {
          toast({ title: `Kelas ${target.name} diarsipkan`, variant: "success" });
          setDeleting(null);
        },
        onError: (err) => toast({ title: errorMessage(err), variant: "error" }),
      });
      return;
    }
    remove.mutate(target.id, {
      onSuccess: () => {
        toast({ title: `Kelas ${target.name} dihapus`, variant: "success" });
        setDeleting(null);
      },
      onError: (err) => {
        if (err instanceof ApiError && err.code === "IN_USE") setDeleteInUse(true);
        else toast({ title: errorMessage(err), variant: "error" });
      },
    });
  };

  const columns: DataTableColumn<ClassItem>[] = [
    {
      key: "name",
      header: "Kelas",
      sortable: true,
      render: (r) => <span className="font-medium">{r.name}</span>,
    },
    { key: "year", header: "Tahun ajaran", width: "w-32", render: (r) => r.academic_year },
    {
      key: "students",
      header: "Siswa aktif",
      width: "w-32",
      align: "right",
      render: (r) => r.active_students,
    },
    {
      key: "teaching",
      header: "Guru pengampu",
      width: "w-48",
      render: (r) =>
        r.subjects_total === 0 ? (
          <span className="text-text-muted">–</span>
        ) : r.subjects_assigned === 0 ? (
          <span className="font-medium text-warning-600">Belum ada pengampu</span>
        ) : (
          `${r.subjects_assigned} dari ${r.subjects_total} mapel`
        ),
    },
    { key: "rooms", header: "Room", width: "w-24", align: "right", render: (r) => r.rooms },
    {
      key: "status",
      header: "Status",
      width: "w-32",
      render: (r) => <StatusBadge kind={r.archived_at ? "archived" : "active"} />,
    },
  ];

  const total = list.data?.meta.total ?? 0;

  return (
    <>
      <PageHeader
        title="Kelas"
        description="Kelas dipakai untuk akun siswa dan guru pengampu, unik per tahun ajaran. Kelas yang sudah dipakai hanya bisa diarsipkan."
      />

      <section aria-label="Tambah kelas" className="rounded-lg bg-surface p-4 shadow-card">
        <form
          onSubmit={submitCreate}
          noValidate
          className="grid gap-3 sm:grid-cols-[1fr_auto_auto] sm:items-start"
        >
          <TextField
            id="class-name"
            ref={nameRef}
            label="Nama kelas baru"
            placeholder="Contoh: 7A"
            value={name}
            onChange={(e) => {
              setName(e.target.value);
              setNameError(undefined);
              setArchiveHit(null);
            }}
            error={nameError}
            maxLength={50}
            autoComplete="off"
          />
          <Select
            id="class-year"
            label="Tahun ajaran"
            value={year}
            onValueChange={setYear}
            options={yearOptions}
            className="sm:w-40"
          />
          <Button type="submit" loading={create.isPending} className="sm:mt-6">
            <Plus aria-hidden="true" />
            Tambah kelas
          </Button>
        </form>
        {formError ? (
          <p role="alert" className="mt-3 text-sm text-danger-600">
            {formError}
          </p>
        ) : null}
        {archiveHit ? (
          <div
            role="status"
            className="mt-3 flex flex-col gap-3 rounded-md border border-border bg-surface-muted p-3"
          >
            <div>
              <p className="text-sm font-medium text-text">
                Kelas {archiveHit.name} ({archiveHit.year}) sudah ada di arsip
              </p>
              <p className="text-sm text-text-muted">
                Pulihkan kelas itu supaya riwayat nilainya tetap tersambung, atau pakai nama lain.
              </p>
            </div>
            <div className="flex flex-wrap gap-2">
              <Button
                size="sm"
                loading={restore.isPending}
                onClick={() => restoreFromArchive(archiveHit)}
              >
                Pulihkan {archiveHit.name}
              </Button>
              <Button
                size="sm"
                variant="secondary"
                onClick={() => {
                  setArchiveHit(null);
                  nameRef.current?.focus();
                  nameRef.current?.select();
                }}
              >
                Ubah nama
              </Button>
            </div>
          </div>
        ) : null}
      </section>

      {nextStep ? (
        <Banner
          variant="info"
          title={`Berikutnya: guru pengampu ${nextStep}`}
          action={
            <Button asChild size="sm" variant="secondary">
              <Link to="/admin/pengampu">Atur pengampu</Link>
            </Button>
          }
        >
          Guru belum bisa membuat room untuk {nextStep} sebelum ada pengampu.
        </Banner>
      ) : null}

      <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
        <FilterChips<Filter>
          label="Filter status kelas"
          value={filter}
          onChange={setFilter}
          options={[
            { value: "active", label: "Aktif", count: list.data?.count_active },
            { value: "archived", label: "Diarsipkan", count: list.data?.count_archived },
          ]}
        />
        <SearchField
          label="Cari kelas"
          value={search}
          onChange={(e) => setSearch(e.target.value)}
          className="sm:w-64"
        />
      </div>

      <DataTable<ClassItem>
        caption="Daftar kelas"
        columns={columns}
        rows={rows}
        rowKey={(r) => r.id}
        loading={list.isPending}
        highlightedRowKey={highlighted}
        sort={sort}
        onSortChange={setSort}
        rowClassName={(r) => (r.archived_at ? "opacity-70" : undefined)}
        empty={
          <EmptyState
            title={
              filter === "archived"
                ? "Belum ada kelas diarsipkan"
                : q
                  ? "Kelas tidak ditemukan"
                  : "Belum ada kelas"
            }
            description={
              filter === "active" && !q ? "Tambahkan kelas pertama lewat form di atas." : undefined
            }
          />
        }
        actions={(row, _i, openUpward) => (
          <RowActionMenu
            label={`Aksi untuk ${row.name}`}
            items={rowActions(row)}
            openUpward={openUpward}
          />
        )}
      />
      <Pagination
        page={page}
        perPage={PER_PAGE}
        total={total}
        itemLabel={filter === "active" ? "kelas aktif" : "kelas diarsipkan"}
        onPageChange={setPage}
      />

      <Banner variant="info">
        Hapus hanya muncul untuk kelas yang belum pernah dipakai siswa, pengampu, atau room. Kelas
        yang diarsipkan tidak muncul di pilihan, tetapi riwayat nilainya tetap utuh.
      </Banner>

      <EditClassDialog
        item={editing}
        yearOptions={yearOptions}
        onOpenChange={(open) => (open ? undefined : setEditing(null))}
        onSaved={(saved) => {
          toast({ title: `Kelas ${saved.name} disimpan`, variant: "success" });
          setHighlighted(saved.id);
          setEditing(null);
        }}
      />

      <ConfirmDialog
        open={archiving !== null}
        onOpenChange={(open) => (open ? undefined : setArchiving(null))}
        title={`Arsipkan kelas ${archiving?.name ?? ""}?`}
        description="Kelas yang diarsipkan tidak muncul di pilihan, tetapi riwayat nilainya tetap utuh."
        confirmLabel="Arsipkan"
        processing={archive.isPending}
        onConfirm={confirmArchive}
      />

      <ConfirmDialog
        open={deleting !== null}
        onOpenChange={(open) => (open ? undefined : setDeleting(null))}
        title={`Hapus kelas ${deleting?.name ?? ""}?`}
        description={
          deleteInUse ? undefined : "Kelas ini belum pernah dipakai, jadi bisa dihapus permanen."
        }
        confirmLabel={deleteInUse ? "Arsipkan kelas" : "Hapus"}
        destructive={!deleteInUse}
        processing={remove.isPending || archive.isPending}
        onConfirm={confirmDelete}
      >
        {deleteInUse ? (
          <Banner variant="warning">
            Kelas ini sudah dipakai. Arsipkan saja supaya riwayat nilai tetap aman.
          </Banner>
        ) : null}
      </ConfirmDialog>
    </>
  );
}

function EditClassDialog({
  item,
  yearOptions,
  onOpenChange,
  onSaved,
}: {
  item: ClassItem | null;
  yearOptions: { value: string; label: string }[];
  onOpenChange: (open: boolean) => void;
  onSaved: (saved: ClassItem) => void;
}) {
  const update = useUpdateClass();
  const [name, setName] = useState("");
  const [year, setYear] = useState("");
  const [errors, setErrors] = useState<{ name?: string; academic_year?: string }>({});
  const [formError, setFormError] = useState<string | undefined>();

  useEffect(() => {
    if (item) {
      setName(item.name);
      setYear(item.academic_year);
      setErrors({});
      setFormError(undefined);
    }
  }, [item]);

  const options = useMemo(
    () =>
      item && !yearOptions.some((o) => o.value === item.academic_year)
        ? [{ value: item.academic_year, label: item.academic_year }, ...yearOptions]
        : yearOptions,
    [item, yearOptions],
  );

  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (!item) return;
    const trimmed = name.trim();
    if (trimmed === "") {
      setErrors({ name: "Wajib diisi" });
      return;
    }
    update.mutate(
      { id: item.id, body: { name: trimmed, academic_year: year } },
      {
        onSuccess: onSaved,
        onError: (err) => {
          if (err instanceof ApiError && err.code === "VALIDATION_ERROR") {
            const fe = fieldErrors(err);
            setErrors({ name: fe.name, academic_year: fe.academic_year });
            if (!fe.name && !fe.academic_year) setFormError(err.message);
          } else if (err instanceof ApiError && err.code === "NAME_IN_ARCHIVE") {
            setErrors({ name: err.message });
          } else {
            setFormError(errorMessage(err));
          }
        },
      },
    );
  };

  return (
    <Dialog
      open={item !== null}
      onOpenChange={(open) => (update.isPending ? undefined : onOpenChange(open))}
    >
      <DialogContent size="sm">
        <form onSubmit={submit} noValidate className="flex flex-col gap-4">
          <DialogHeader>
            <DialogTitle>Ubah kelas</DialogTitle>
          </DialogHeader>
          {formError ? (
            <p role="alert" className="rounded-md bg-danger-50 px-3 py-2 text-sm text-danger-600">
              {formError}
            </p>
          ) : null}
          <TextField
            id="edit-class-name"
            label="Nama kelas"
            value={name}
            onChange={(e) => {
              setName(e.target.value);
              setErrors((er) => ({ ...er, name: undefined }));
            }}
            error={errors.name}
            maxLength={50}
            autoFocus
          />
          <Select
            id="edit-class-year"
            label="Tahun ajaran"
            value={year}
            onValueChange={setYear}
            options={options}
            error={errors.academic_year}
          />
          <DialogFooter>
            <Button
              type="button"
              variant="secondary"
              disabled={update.isPending}
              onClick={() => onOpenChange(false)}
            >
              Batal
            </Button>
            <Button type="submit" loading={update.isPending}>
              Simpan
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
