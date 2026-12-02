import { useQuery } from "@tanstack/react-query";
import { Link, createFileRoute } from "@tanstack/react-router";
import { Archive, ArchiveRestore, Pencil, Plus, Trash2 } from "lucide-react";
import { useEffect, useMemo, useRef, useState, type FormEvent } from "react";

import { ApiError, errorMessage, type SubjectItem } from "@/api/client";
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
import { StatusBadge } from "@/components/ui/status-badge";
import { TextField } from "@/components/ui/text-field";
import { useToast } from "@/components/ui/toast";
import { fieldErrors } from "@/lib/admin/errors";
import { formatShortDate } from "@/lib/admin/format";
import {
  useArchiveSubject,
  useCreateSubject,
  useDeleteSubject,
  useRestoreSubject,
  useUpdateSubject,
} from "@/lib/admin/hooks";
import { subjectsQueryOptions } from "@/lib/admin/queries";
import { useDebouncedValue } from "@/lib/admin/useDebouncedValue";
import { usePageTitle } from "@/lib/branding/BrandingProvider";
import { cn } from "@/lib/utils";

export const Route = createFileRoute("/_authed/admin/mapel")({
  component: SubjectsPage,
});

type Filter = "active" | "archived" | "all";
const PER_PAGE = 20;

function SubjectsPage() {
  usePageTitle("Mata pelajaran");
  const { toast } = useToast();

  const [filter, setFilter] = useState<Filter>("active");
  const [search, setSearch] = useState("");
  const q = useDebouncedValue(search.trim());
  const [page, setPage] = useState(1);
  const [sort, setSort] = useState<SortState | undefined>({ key: "name", direction: "asc" });
  const [highlighted, setHighlighted] = useState<string | null>(null);
  const list = useQuery(
    subjectsQueryOptions({ status: filter, q: q || undefined, page, per_page: PER_PAGE }),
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

  const nameRef = useRef<HTMLInputElement>(null);
  const [name, setName] = useState("");
  const [nameError, setNameError] = useState<string | undefined>();
  const [formError, setFormError] = useState<string | undefined>();
  const [archiveHit, setArchiveHit] = useState<{ id: string; name: string } | null>(null);
  const [nextStep, setNextStep] = useState<string | null>(null);
  const create = useCreateSubject();
  const restore = useRestoreSubject();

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
      { name: trimmed },
      {
        onSuccess: (created) => {
          toast({ title: `${created.name} ditambahkan`, variant: "success" });
          setHighlighted(created.id);
          setNextStep(created.name);
          setName("");
          if (filter === "archived") setFilter("active");
          nameRef.current?.focus();
        },
        onError: (err) => {
          if (err instanceof ApiError && err.code === "NAME_IN_ARCHIVE" && err.archivedId) {
            setArchiveHit({ id: err.archivedId, name: trimmed });
          } else if (err instanceof ApiError && err.code === "VALIDATION_ERROR") {
            setNameError(fieldErrors(err).name ?? err.message);
            nameRef.current?.focus();
          } else {
            setFormError(errorMessage(err));
          }
        },
      },
    );
  };

  const [editing, setEditing] = useState<SubjectItem | null>(null);
  const [archiving, setArchiving] = useState<SubjectItem | null>(null);
  const [deleting, setDeleting] = useState<SubjectItem | null>(null);
  const [deleteInUse, setDeleteInUse] = useState(false);
  const archive = useArchiveSubject();
  const remove = useDeleteSubject();

  const rowActions = (row: SubjectItem): RowAction[] => {
    const items: RowAction[] = [{ label: "Ubah", icon: Pencil, onSelect: () => setEditing(row) }];
    if (row.archived_at) {
      items.push({
        label: "Pulihkan",
        icon: ArchiveRestore,
        onSelect: () =>
          restore.mutate(row.id, {
            onSuccess: () => toast({ title: `${row.name} dipulihkan`, variant: "success" }),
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
        toast({ title: `${target.name} diarsipkan`, variant: "success" });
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
          toast({ title: `${target.name} diarsipkan`, variant: "success" });
          setDeleting(null);
        },
        onError: (err) => toast({ title: errorMessage(err), variant: "error" }),
      });
      return;
    }
    remove.mutate(target.id, {
      onSuccess: () => {
        toast({ title: `${target.name} dihapus`, variant: "success" });
        setDeleting(null);
      },
      onError: (err) => {
        if (err instanceof ApiError && err.code === "IN_USE") setDeleteInUse(true);
        else toast({ title: errorMessage(err), variant: "error" });
      },
    });
  };

  const columns: DataTableColumn<SubjectItem>[] = [
    {
      key: "name",
      header: "Mata pelajaran",
      sortable: true,
      render: (r) => (
        <div className="flex flex-col">
          <span className="font-medium">{r.name}</span>
          {r.archived_at ? (
            <span className="text-xs text-text-muted">
              Diarsipkan {formatShortDate(r.archived_at)}
            </span>
          ) : null}
        </div>
      ),
    },
    {
      key: "teachers",
      header: "Guru pengampu",
      width: "w-40",
      render: (r) =>
        r.teachers > 0 ? `${r.teachers} guru` : <span className="text-text-muted">–</span>,
    },
    {
      key: "classes",
      header: "Kelas diampu",
      width: "w-48",
      render: (r) =>
        r.classes_total === 0 ? (
          <span className="text-text-muted">–</span>
        ) : r.classes_assigned === 0 ? (
          <span className="font-medium text-warning-600">Belum ada pengampu</span>
        ) : (
          <span className={cn(r.classes_assigned < r.classes_total && "text-warning-600")}>
            {r.classes_assigned} dari {r.classes_total} kelas
          </span>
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
  const countAll = (list.data?.count_active ?? 0) + (list.data?.count_archived ?? 0);
  const itemLabel =
    filter === "active"
      ? "mata pelajaran aktif"
      : filter === "archived"
        ? "mata pelajaran diarsipkan"
        : "mata pelajaran";

  return (
    <>
      <PageHeader
        title="Mata pelajaran"
        description="Guru hanya bisa membuat room untuk mata pelajaran dan kelas yang dia ampu."
      />

      <section aria-label="Tambah mata pelajaran" className="rounded-lg bg-surface p-4 shadow-card">
        <form
          onSubmit={submitCreate}
          noValidate
          className="grid gap-3 sm:grid-cols-[1fr_auto] sm:items-start"
        >
          <TextField
            id="subject-name"
            ref={nameRef}
            label="Nama mata pelajaran baru"
            placeholder="Contoh: Pendidikan Pancasila"
            value={name}
            onChange={(e) => {
              setName(e.target.value);
              setNameError(undefined);
              setArchiveHit(null);
            }}
            error={nameError}
            maxLength={100}
            autoComplete="off"
          />
          <Button type="submit" loading={create.isPending} className="sm:mt-6">
            <Plus aria-hidden="true" />
            Tambah mata pelajaran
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
              <p className="text-sm font-medium text-text">{archiveHit.name} sudah ada di arsip</p>
              <p className="text-sm text-text-muted">
                Pulihkan supaya riwayat nilainya tetap tersambung.
              </p>
            </div>
            <div className="flex flex-wrap gap-2">
              <Button
                size="sm"
                loading={restore.isPending}
                onClick={() =>
                  restore.mutate(archiveHit.id, {
                    onSuccess: (restored) => {
                      toast({ title: `${restored.name} dipulihkan`, variant: "success" });
                      setArchiveHit(null);
                      setName("");
                      setHighlighted(restored.id);
                      if (filter === "archived") setFilter("active");
                    },
                    onError: (err) => setFormError(errorMessage(err)),
                  })
                }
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
          title="Berikutnya: tetapkan pengampu"
          action={
            <Button asChild size="sm" variant="secondary">
              <Link to="/admin/pengampu">Atur pengampu</Link>
            </Button>
          }
        >
          Pilih guru untuk tiap kelas yang belajar {nextStep}.
        </Banner>
      ) : null}

      <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
        <FilterChips<Filter>
          label="Filter status mata pelajaran"
          value={filter}
          onChange={setFilter}
          options={[
            { value: "active", label: "Aktif", count: list.data?.count_active },
            { value: "archived", label: "Diarsipkan", count: list.data?.count_archived },
            { value: "all", label: "Semua", count: list.data ? countAll : undefined },
          ]}
        />
        <SearchField
          label="Cari mata pelajaran"
          value={search}
          onChange={(e) => setSearch(e.target.value)}
          className="sm:w-64"
        />
      </div>

      <DataTable<SubjectItem>
        caption="Daftar mata pelajaran"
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
            title={q ? "Mata pelajaran tidak ditemukan" : "Belum ada mata pelajaran"}
            description={
              !q && filter !== "archived"
                ? "Tambahkan mata pelajaran pertama lewat form di atas."
                : undefined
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
        itemLabel={itemLabel}
        onPageChange={setPage}
      />

      <EditSubjectDialog
        item={editing}
        onOpenChange={(open) => (open ? undefined : setEditing(null))}
        onSaved={(saved) => {
          toast({ title: `${saved.name} disimpan`, variant: "success" });
          setHighlighted(saved.id);
          setEditing(null);
        }}
      />

      <ConfirmDialog
        open={archiving !== null}
        onOpenChange={(open) => (open ? undefined : setArchiving(null))}
        title={`Arsipkan ${archiving?.name ?? ""}?`}
        description="Mata pelajaran yang diarsipkan tidak muncul di pilihan, tetapi riwayat nilainya tetap utuh."
        confirmLabel="Arsipkan"
        processing={archive.isPending}
        onConfirm={confirmArchive}
      />

      <ConfirmDialog
        open={deleting !== null}
        onOpenChange={(open) => (open ? undefined : setDeleting(null))}
        title={`Hapus ${deleting?.name ?? ""}?`}
        description={
          deleteInUse
            ? undefined
            : "Mata pelajaran ini belum pernah dipakai, jadi bisa dihapus permanen."
        }
        confirmLabel={deleteInUse ? "Arsipkan mata pelajaran" : "Hapus"}
        destructive={!deleteInUse}
        processing={remove.isPending || archive.isPending}
        onConfirm={confirmDelete}
      >
        {deleteInUse ? (
          <Banner variant="warning">
            Mata pelajaran ini sudah dipakai. Arsipkan saja supaya riwayat nilai tetap aman.
          </Banner>
        ) : null}
      </ConfirmDialog>
    </>
  );
}

function EditSubjectDialog({
  item,
  onOpenChange,
  onSaved,
}: {
  item: SubjectItem | null;
  onOpenChange: (open: boolean) => void;
  onSaved: (saved: SubjectItem) => void;
}) {
  const update = useUpdateSubject();
  const [name, setName] = useState("");
  const [error, setError] = useState<string | undefined>();
  const [formError, setFormError] = useState<string | undefined>();

  useEffect(() => {
    if (item) {
      setName(item.name);
      setError(undefined);
      setFormError(undefined);
    }
  }, [item]);

  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (!item) return;
    const trimmed = name.trim();
    if (trimmed === "") {
      setError("Wajib diisi");
      return;
    }
    update.mutate(
      { id: item.id, body: { name: trimmed } },
      {
        onSuccess: onSaved,
        onError: (err) => {
          if (
            err instanceof ApiError &&
            (err.code === "VALIDATION_ERROR" || err.code === "NAME_IN_ARCHIVE")
          ) {
            setError(fieldErrors(err).name ?? err.message);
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
            <DialogTitle>Ubah mata pelajaran</DialogTitle>
          </DialogHeader>
          {formError ? (
            <p role="alert" className="rounded-md bg-danger-50 px-3 py-2 text-sm text-danger-600">
              {formError}
            </p>
          ) : null}
          <TextField
            id="edit-subject-name"
            label="Nama mata pelajaran"
            value={name}
            onChange={(e) => {
              setName(e.target.value);
              setError(undefined);
            }}
            error={error}
            maxLength={100}
            autoFocus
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
