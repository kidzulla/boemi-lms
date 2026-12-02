import type { Meta, StoryObj } from "@storybook/react-vite";
import { useState } from "react";

import {
  EMPTY_FILTERS,
  FILTER_COLUMNS,
  applyFilters,
  filterOptions,
  type FilterColumn,
  type FilterOption,
  type MonitorFilters,
} from "@/lib/monitor";
import { PARTICIPANTS, PARTICIPANTS_B_CLOSED, ROOM_TITLES, SERVER_NOW } from "./fixtures";
import { MonitorFilterSheet } from "./MonitorFilterSheet";
import { MonitorParticipantCard } from "./MonitorParticipantCard";

/** Versi HP dashboard pengawas: `MonitorParticipantCard` dan `MonitorFilterSheet`. */
const meta = {
  title: "Monitor/HP",
  component: MonitorParticipantCard,
  globals: { viewport: { value: "mobile1" } },
  args: {
    participant: PARTICIPANTS[0],
    title: ROOM_TITLES.K7M4QX,
    serverNow: SERVER_NOW,
    elapsedMs: 0,
  },
  decorators: [
    (Story) => (
      <div className="max-w-sm">
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof MonitorParticipantCard>;

export default meta;
type Story = StoryObj<typeof meta>;

export const KartuPerluDitegur: Story = {};
/** Sisa < 5 menit: waktu berwarna warning. */
export const KartuSisaSedikit: Story = { args: { participant: PARTICIPANTS[1] } };
export const KartuKeluarHalaman: Story = { args: { participant: PARTICIPANTS[2] } };
export const KartuBelumMulai: Story = { args: { participant: PARTICIPANTS[3] } };
export const KartuTerkirimPelanggaran: Story = { args: { participant: PARTICIPANTS[4] } };
export const KartuTerkirimSiswa: Story = { args: { participant: PARTICIPANTS[5] } };
export const KartuRoomDitutup: Story = {
  args: { participant: PARTICIPANTS_B_CLOSED[6], title: ROOM_TITLES.P3HW9R },
};
export const KartuTidakMengerjakan: Story = {
  args: { participant: PARTICIPANTS_B_CLOSED[7], title: ROOM_TITLES.P3HW9R },
};

function SheetDemo({
  initial = EMPTY_FILTERS,
  openColumn,
}: {
  initial?: MonitorFilters;
  openColumn?: FilterColumn;
}) {
  const [filters, setFilters] = useState(initial);
  const ctx = { titles: ROOM_TITLES };
  const options = {} as Record<FilterColumn, FilterOption[]>;
  for (const c of FILTER_COLUMNS) options[c] = filterOptions(PARTICIPANTS, c, filters, "", ctx);
  return (
    <MonitorFilterSheet
      open
      onOpenChange={() => undefined}
      options={options}
      filters={filters}
      onFilterChange={(column, values) => setFilters((f) => ({ ...f, [column]: values }))}
      onClear={() => setFilters(EMPTY_FILTERS)}
      shownCount={applyFilters(PARTICIPANTS, filters, "", ctx).length}
      titles={ROOM_TITLES}
      defaultOpenColumn={openColumn}
    />
  );
}

/** Bottom sheet "Filter siswa": semua dropdown tertutup. */
export const FilterTertutup: StoryObj<typeof SheetDemo> = { render: () => <SheetDemo /> };
export const FilterKelasTerbuka: StoryObj<typeof SheetDemo> = {
  render: () => <SheetDemo openColumn="class" />,
};
export const FilterAdaPilihan: StoryObj<typeof SheetDemo> = {
  render: () => <SheetDemo initial={{ ...EMPTY_FILTERS, class: ["8A"], room: ["K7M4QX"] }} />,
};
export const FilterRoomTerbuka: StoryObj<typeof SheetDemo> = {
  render: () => <SheetDemo openColumn="room" />,
};
