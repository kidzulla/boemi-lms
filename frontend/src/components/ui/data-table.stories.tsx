import type { Meta, StoryObj } from "@storybook/react-vite";
import { useState } from "react";

import { Button } from "./button";
import { DataTable, type DataTableColumn, type SortState } from "./data-table";
import { EmptyState } from "./empty-state";
import { Pagination } from "./pagination";
import { RowActionMenu } from "./row-action-menu";
import { StatusBadge } from "./status-badge";

interface Row {
  id: string;
  name: string;
  year: string;
  students: number;
  status: "active" | "archived";
}

const rows: Row[] = [
  { id: "1", name: "7A", year: "2026/2027", students: 32, status: "active" },
  { id: "2", name: "7B", year: "2026/2027", students: 30, status: "active" },
  { id: "3", name: "8A", year: "2026/2027", students: 28, status: "active" },
  { id: "4", name: "8B", year: "2026/2027", students: 29, status: "active" },
  { id: "5", name: "9A", year: "2025/2026", students: 0, status: "archived" },
];

const columns: DataTableColumn<Row>[] = [
  {
    key: "name",
    header: "Kelas",
    sortable: true,
    render: (r) => <span className="font-medium">{r.name}</span>,
  },
  { key: "year", header: "Tahun ajaran", render: (r) => r.year },
  { key: "students", header: "Siswa aktif", align: "right", render: (r) => r.students },
  {
    key: "status",
    header: "Status",
    render: (r) => <StatusBadge kind={r.status === "active" ? "active" : "archived"} />,
  },
];

function Demo(props: Partial<React.ComponentProps<typeof DataTable<Row>>>) {
  const [sort, setSort] = useState<SortState | undefined>(props.sort);
  return (
    <DataTable<Row>
      columns={columns}
      rows={rows}
      rowKey={(r) => r.id}
      sort={sort}
      onSortChange={setSort}
      actions={(r, _i, openUpward) => (
        <RowActionMenu
          label={`Aksi untuk ${r.name}`}
          openUpward={openUpward}
          items={[
            { label: "Ubah", onSelect: () => undefined },
            { label: "Hapus", onSelect: () => undefined, danger: true },
          ]}
        />
      )}
      {...props}
    />
  );
}

const meta = {
  title: "UI/DataTable",
  component: Demo,
} satisfies Meta<typeof Demo>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {};
export const Sorted: Story = { args: { sort: { key: "name", direction: "desc" } } };
export const Loading: Story = { args: { loading: true } };
export const Empty: Story = {
  args: {
    rows: [],
    empty: (
      <EmptyState
        title="Belum ada kelas"
        description="Tambahkan kelas pertama lewat form di atas."
        action={<Button>Tambah kelas</Button>}
      />
    ),
  },
};
export const Highlighted: Story = { args: { highlightedRowKey: "2" } };
export const WithPagination: Story = {
  render: (args) => (
    <div className="flex flex-col gap-2">
      <Demo {...args} />
      <Pagination
        page={1}
        perPage={5}
        total={42}
        itemLabel="kelas aktif"
        onPageChange={() => undefined}
      />
    </div>
  ),
};
