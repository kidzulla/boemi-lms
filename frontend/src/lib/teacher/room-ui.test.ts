import type { ParticipantStatus } from "@/api/client";
import {
  RANGE_ORDER_ERROR,
  combine,
  draftFromValue,
  monthGrid,
  pickDay,
  scheduleError,
  scheduleSummary,
  scheduleValue,
  timeOptions,
} from "./date-range";
import { formatSchedule, personInitials, shuffleLabel } from "./format";
import { compressionLabel, rejectReason } from "./image-file";
import { keyLetter, outsideCaption, participantStats, questionReadiness } from "./room-stats";

const p = (status: ParticipantStatus, inTarget: boolean, violations = 0) => ({
  status,
  in_target_class: inTarget,
  violation_count: violations,
});

describe("participantStats", () => {
  const rows = [
    p("submitted", true),
    p("submitted", true, 2),
    p("in_progress", true, 1),
    p("not_started", true),
    p("submitted", false),
  ];

  it("counts target-class students apart from students outside the target classes", () => {
    const s = participantStats(rows, true);
    expect(s).toMatchObject({
      total: 5,
      submitted: 3,
      inProgress: 1,
      notStarted: 1,
      targetTotal: 4,
      targetSubmitted: 2,
      outside: 1,
      withViolations: 2,
    });
    expect(outsideCaption(s.outside)).toBe("+1 siswa di luar kelas sasaran");
    expect(outsideCaption(0)).toBeUndefined();
  });

  it("treats everyone as one group when the room has no target class", () => {
    const s = participantStats(
      rows.map((r) => ({ ...r, in_target_class: false })),
      false,
    );
    expect(s.targetTotal).toBe(5);
    expect(s.targetSubmitted).toBe(3);
    expect(s.outside).toBe(0);
  });
});

describe("question readiness", () => {
  const q = (...keys: boolean[]) => ({
    options: keys.map((is_correct, i) => ({ id: String(i), is_correct, position: i + 1 })),
  });

  it("names the key letter only when there is exactly one key", () => {
    expect(keyLetter(q(false, true, false))).toBe("B");
    expect(keyLetter(q(false, false))).toBeNull();
    expect(keyLetter(q(true, true))).toBeNull();
  });

  it("is ready when every question has a key", () => {
    expect(questionReadiness([q(true, false), q(false, true)])).toEqual({
      total: 2,
      missingKey: [],
      ready: true,
    });
    expect(questionReadiness([q(true, false), q(false, false)]).missingKey).toEqual([2]);
    expect(questionReadiness([]).ready).toBe(false);
  });
});

describe("date range", () => {
  it("builds a Monday-first month grid", () => {
    // 1 November 2026 jatuh pada hari Minggu: enam sel kosong lebih dulu.
    const cells = monthGrid(2026, 10);
    expect(cells.slice(0, 6).every((c) => c.day === null)).toBe(true);
    expect(cells[6]).toEqual({ day: "2026-11-01", label: "1" });
    expect(cells).toHaveLength(36);
  });

  it("picks start, then end, and restarts when clicking before the start", () => {
    let r = pickDay({ start: null, end: null }, "2026-11-18");
    expect(r).toEqual({ start: "2026-11-18", end: null });
    r = pickDay(r, "2026-11-18");
    expect(r).toEqual({ start: "2026-11-18", end: "2026-11-18" });
    r = pickDay(r, "2026-11-20");
    expect(r).toEqual({ start: "2026-11-20", end: null });
    expect(pickDay(r, "2026-11-19")).toEqual({ start: "2026-11-19", end: null });
  });

  it("rejects a closing time before the start on the same day", () => {
    const draft = { start: "2026-11-18", end: null, startTime: "08.00", endTime: "08.00" };
    expect(scheduleError(draft)).toBe(RANGE_ORDER_ERROR);
    expect(scheduleError({ ...draft, endTime: "09.30" })).toBeNull();
    expect(scheduleError({ ...draft, end: "2026-11-19" })).toBeNull();
    expect(scheduleError({ ...draft, start: null })).toBeNull();
  });

  it("round-trips local times through ISO values", () => {
    const draft = { start: "2026-11-18", end: null, startTime: "08.00", endTime: "09.30" };
    const value = scheduleValue(draft);
    expect(value.start_label_at).toBe(combine("2026-11-18", "08.00"));
    expect(draftFromValue(value.start_label_at, value.end_label_at)).toEqual({
      ...draft,
      end: "2026-11-18",
    });
    expect(scheduleSummary(draft)).toBe("18 Nov 2026, 08.00 – 09.30");
    expect(scheduleSummary({ ...draft, end: "2026-11-19" })).toBe(
      "18 Nov 2026, 08.00 – 19 Nov 2026, 09.30",
    );
    expect(scheduleValue({ ...draft, start: null })).toEqual({
      start_label_at: null,
      end_label_at: null,
    });
  });

  it("offers half-hour slots plus an off-grid existing value", () => {
    const opts = timeOptions(["07.15"]);
    expect(opts).toHaveLength(49);
    expect(opts).toContain("07.15");
    expect(opts[0]).toBe("00.00");
  });
});

describe("room formatting", () => {
  it("formats schedules on one day and across days", () => {
    const start = combine("2026-11-18", "08.00");
    expect(formatSchedule(start, combine("2026-11-18", "09.30"))).toBe("18 Nov 2026, 08.00–09.30");
    expect(formatSchedule(start, combine("2026-11-19", "09.30"))).toBe(
      "18 Nov 2026, 08.00 – 19 Nov 2026, 09.30",
    );
    expect(formatSchedule(null, null)).toBe("–");
  });

  it("summarises shuffling and initials", () => {
    expect(shuffleLabel({ shuffle_questions: true, shuffle_options: true })).toBe(
      "Soal dan opsi diacak",
    );
    expect(shuffleLabel({ shuffle_questions: false, shuffle_options: false })).toBe("Tidak diacak");
    expect(personInitials("Sari Wulandari")).toBe("SW");
    expect(personInitials("budi")).toBe("B");
  });
});

describe("image file checks", () => {
  it("explains unsupported formats like HEIC", () => {
    expect(rejectReason({ name: "usus-besar.heic", type: "image/heic" })).toBe(
      "Format HEIC belum didukung. Pakai JPG, PNG, atau WebP.",
    );
    expect(rejectReason({ name: "a.jpg", type: "image/jpeg" })).toBeNull();
  });

  it("describes the size before and after compression", () => {
    expect(compressionLabel(4.2 * 1024 * 1024, 310 * 1024)).toBe(
      "4,2 MB → 310 KB setelah dikecilkan otomatis",
    );
    expect(compressionLabel(100 * 1024, 100 * 1024)).toBe("100 KB, tidak perlu dikecilkan");
  });
});
