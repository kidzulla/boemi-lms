import type { Meta, StoryObj } from "@storybook/react-vite";
import { useState } from "react";

import type { MonitorParticipant } from "@/api/client";
import {
  EMPTY_FILTERS,
  FILTER_COLUMNS,
  applyFilters,
  filterOptions,
  sortParticipants,
  type FilterColumn,
  type FilterOption,
  type MonitorFilters,
} from "@/lib/monitor";
import { PARTICIPANTS, PARTICIPANTS_B_CLOSED, ROOM_TITLES, SERVER_NOW } from "./fixtures";
import { MonitorTable, type MonitorEmptyKind } from "./MonitorTable";

function Demo({
  rows = PARTICIPANTS,
  initial = EMPTY_FILTERS,
  emptyKind,
  openColumn,
}: {
  rows?: MonitorParticipant[];
  initial?: MonitorFilters;
  emptyKind?: MonitorEmptyKind;
  openColumn?: FilterColumn;
}) {
  const [filters, setFilters] = useState(initial);
  const ctx = { titles: ROOM_TITLES };
  const options = {} as Record<FilterColumn, FilterOption[]>;
  for (const c of FILTER_COLUMNS) options[c] = filterOptions(rows, c, filters, "", ctx);
  return (
    <MonitorTable
      rows={sortParticipants(applyFilters(rows, filters, "", ctx))}
      titles={ROOM_TITLES}
      serverNow={SERVER_NOW}
      elapsedMs={0}
      filterOptions={options}
      filters={filters}
      onFilterChange={(column, values) => setFilters((f) => ({ ...f, [column]: values }))}
      emptyKind={emptyKind}
      onAdd={() => undefined}
      defaultOpenColumn={openColumn}
    />
  );
}

const meta = {
  title: "Monitor/MonitorTable",
  component: Demo,
  parameters: { layout: "padded" },
} satisfies Meta<typeof Demo>;

export default meta;
type Story = StoryObj<typeof meta>;

/** Perlu ditegur (latar warning) di atas, lalu sisa waktu terkecil; nama ujian 2 baris + tooltip. */
export const Default: Story = {};
export const FilterKelasTerbuka: Story = { args: { openColumn: "class" } };
export const FilterAktif: Story = {
  args: { initial: { ...EMPTY_FILTERS, class: ["8A", "8B"], status: ["attention"] } },
};
export const RoomDitutup: Story = { args: { rows: PARTICIPANTS_B_CLOSED } };
export const TidakCocokFilter: Story = {
  args: { initial: { ...EMPTY_FILTERS, class: ["9A"], status: ["attention"] } },
};
export const BelumAdaRoom: Story = { args: { rows: [], emptyKind: "no-rooms" } };
export const Memuat: Story = { args: { rows: [], emptyKind: "loading" } };
