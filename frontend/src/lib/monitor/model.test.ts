import {
  PARTICIPANTS,
  PARTICIPANTS_B_CLOSED,
  ROOM_TITLES,
  SERVER_NOW,
} from "@/components/monitor/fixtures";
import {
  DISPLAY_STATUS_LABEL,
  DISPLAY_STATUS_ORDER,
  EMPTY_FILTERS,
  applyFilters,
  closedRoomNote,
  displayStatus,
  filterOptions,
  formatCountdown,
  newViolations,
  remainingSeconds,
  rowKey,
  sortParticipants,
  violationLabel,
} from "./model";
import { MONITOR_ROOMS_KEY, loadRooms, loadSoundOn, saveRooms, saveSoundOn } from "./storage";

const ctx = { titles: ROOM_TITLES };

describe("urutan baris (docs/TRD.md 6.11, FR-58)", () => {
  it("Perlu ditegur → sedang mengerjakan (sisa terkecil) → belum mulai → terkirim → tidak mengerjakan", () => {
    const names = sortParticipants(PARTICIPANTS_B_CLOSED).map((p) => p.full_name);
    expect(names).toEqual([
      "Salsabila Putri",
      "Ahmad Fauzi",
      "Bunga Citra Lestari Wulandari",
      "Dimas Prasetyo",
      "Eka Ramadhani",
      "Fajar Nugraha",
      "Gita Anjani",
      "Hadi Santoso",
    ]);
    expect(displayStatus(PARTICIPANTS_B_CLOSED[7])).toBe("not_taken");
  });
});

describe("filter kolom dan cari nama (FR-62)", () => {
  it("menggabungkan kolom (AND) dan pilihan dalam satu kolom (OR)", () => {
    const rows = applyFilters(PARTICIPANTS, { ...EMPTY_FILTERS, class: ["8A", "8B"] }, "", ctx);
    expect(rows).toHaveLength(6);
    const attention = applyFilters(
      PARTICIPANTS,
      { ...EMPTY_FILTERS, class: ["8B"], status: ["attention"] },
      "",
      ctx,
    );
    expect(attention.map((p) => p.full_name)).toEqual(["Salsabila Putri"]);
  });

  it("cari nama tidak peka huruf besar dan filter Ujian memakai judul room", () => {
    expect(applyFilters(PARTICIPANTS, EMPTY_FILTERS, "  sALSA ", ctx)).toHaveLength(1);
    const exam = applyFilters(
      PARTICIPANTS,
      { ...EMPTY_FILTERS, exam: ["Kuis IPS Bab 3"] },
      "",
      ctx,
    );
    expect(exam).toHaveLength(2);
    expect(exam.every((p) => p.room_code === "P3HW9R")).toBe(true);
  });

  it("jumlah pilihan dihitung setelah filter kolom lain, pilihan terpilih tetap tampil", () => {
    const filters = { ...EMPTY_FILTERS, room: ["P3HW9R"], class: ["8A"] };
    expect(filterOptions(PARTICIPANTS, "class", filters, "", ctx)).toEqual([
      { value: "8A", label: "8A", count: 0 },
      { value: "8B", label: "8B", count: 0 },
      { value: "9A", label: "9A", count: 2 },
    ]);
    const statuses = filterOptions(PARTICIPANTS, "status", EMPTY_FILTERS, "", ctx);
    expect(statuses.map((o) => o.label)).toEqual([
      "Perlu ditegur",
      "Sedang mengerjakan",
      "Belum mulai",
      "Sudah mengirim",
    ]);
  });
});

describe("pelanggaran baru untuk bunyi + toast (FR-61)", () => {
  const bumped = PARTICIPANTS.map((p) =>
    p.full_name === "Ahmad Fauzi"
      ? {
          ...p,
          violation_count: 1,
          needs_attention: true,
          last_violation_kind: "tab_hidden" as const,
          last_violation_at: SERVER_NOW,
        }
      : p,
  );

  it("snapshot pertama tidak memicu apa pun", () => {
    expect(newViolations(undefined, bumped, new Set(bumped.map(rowKey)))).toEqual([]);
  });

  it("hanya siswa yang naik dan sedang tampil (lolos filter)", () => {
    const all = new Set(bumped.map(rowKey));
    expect(newViolations(PARTICIPANTS, bumped, all).map((p) => p.full_name)).toEqual([
      "Ahmad Fauzi",
    ]);
    const only8B = new Set(
      applyFilters(bumped, { ...EMPTY_FILTERS, class: ["8B"] }, "", ctx).map(rowKey),
    );
    expect(newViolations(PARTICIPANTS, bumped, only8B)).toEqual([]);
  });
});

describe("format", () => {
  it("sisa waktu dari jam server dikurangi waktu sejak diambil", () => {
    const deadline = new Date(Date.parse(SERVER_NOW) + 90_000).toISOString();
    expect(remainingSeconds(deadline, SERVER_NOW, 30_000)).toBe(60);
    expect(remainingSeconds(deadline, SERVER_NOW, 200_000)).toBe(0);
    expect(remainingSeconds(null, SERVER_NOW, 0)).toBeNull();
    expect(formatCountdown(61)).toBe("01:01");
    expect(formatCountdown(3725)).toBe("1:02:05");
  });

  it("jam kejadian pelanggaran, bukan 'x menit lalu'", () => {
    const at = new Date(2026, 10, 22, 9, 17).toISOString();
    expect(
      violationLabel({
        status: "in_progress",
        violation_count: 1,
        last_violation_kind: "tab_hidden",
        last_violation_at: at,
      }),
    ).toBe("Pindah tab · 09.17");
    // Batas room bisa lebih dari 2 (S15): selama masih mengerjakan, jenisnya tetap tampil.
    expect(
      violationLabel({
        status: "in_progress",
        violation_count: 3,
        last_violation_kind: "window_blur",
        last_violation_at: at,
      }),
    ).toBe("Jendela tidak aktif · 09.17");
    expect(
      violationLabel({
        status: "submitted",
        violation_count: 2,
        last_violation_kind: "window_blur",
        last_violation_at: at,
      }),
    ).toBe("Terakhir · 09.17");
    expect(
      violationLabel({
        status: "in_progress",
        violation_count: 0,
        last_violation_kind: null,
        last_violation_at: null,
      }),
    ).toBeNull();
    expect(closedRoomNote(new Date(2026, 10, 22, 10, 42).toISOString())).toBe(
      "Ditutup guru 10.42 · tidak diperbarui lagi",
    );
  });
});

describe("daftar room di perangkat (localStorage boemi.monitor.rooms)", () => {
  beforeEach(() => window.localStorage.clear());

  it("per pengguna, kode dinormalisasi, nilai rusak dibuang", () => {
    saveRooms("u1", ["K7M4QX", "P3HW9R"]);
    saveRooms("u2", ["T8NB2C"]);
    expect(loadRooms("u1")).toEqual(["K7M4QX", "P3HW9R"]);
    expect(loadRooms("u2")).toEqual(["T8NB2C"]);
    window.localStorage.setItem(
      MONITOR_ROOMS_KEY,
      JSON.stringify({ u1: ["k7m4qx", "K7M4QX", "bad", 42] }),
    );
    expect(loadRooms("u1")).toEqual(["K7M4QX"]);
    window.localStorage.setItem(MONITOR_ROOMS_KEY, "{rusak");
    expect(loadRooms("u1")).toEqual([]);
  });

  it("bunyi menyala bawaan dan diingat", () => {
    expect(loadSoundOn()).toBe(true);
    saveSoundOn(false);
    expect(loadSoundOn()).toBe(false);
  });
});

describe("batas pelanggaran per room (S15, FR-74)", () => {
  const base = { status: "in_progress" as const, needs_attention: true };

  it("Kesempatan terakhir di atas Perlu ditegur", () => {
    expect(displayStatus({ ...base, last_chance: true })).toBe("last_chance");
    expect(displayStatus({ ...base, last_chance: false })).toBe("attention");
    expect(displayStatus({ status: "in_progress", needs_attention: false })).toBe("in_progress");
    expect(DISPLAY_STATUS_ORDER.indexOf("last_chance")).toBeLessThan(
      DISPLAY_STATUS_ORDER.indexOf("attention"),
    );
    expect(DISPLAY_STATUS_LABEL.last_chance).toBe("Kesempatan terakhir");
  });
});
