import {
  HISTORY_FILTER_OPTIONS,
  SUBMIT_REASON_LABEL,
  formatHistoryDate,
  historyCaption,
  historyTakenDate,
  isHistoryFilter,
} from "./format";

describe("history format", () => {
  it("formats the date in Indonesian without time", () => {
    expect(formatHistoryDate("2026-11-20T00:00:00Z")).toMatch(/^20 Nov 2026$/);
    expect(formatHistoryDate(null)).toBe("");
    expect(formatHistoryDate("bukan tanggal")).toBe("");
  });

  it("uses the submit time, then the start time, then a dash", () => {
    expect(
      historyTakenDate({
        status: "score_available",
        score: 80,
        correct_count: 8,
        total_questions: 10,
        started_at: "2026-11-19T01:00:00Z",
        submitted_at: "2026-11-20T02:00:00Z",
        submit_reason: "manual",
      }),
    ).toMatch(/20 Nov 2026/);
    expect(
      historyTakenDate({
        status: "waiting_result",
        started_at: "2026-11-19T01:00:00Z",
        submitted_at: null,
        in_progress: true,
      }),
    ).toMatch(/19 Nov 2026/);
    expect(historyTakenDate({ status: "not_taken" })).toBe("–");
  });

  it("recognises the four filter values", () => {
    for (const opt of HISTORY_FILTER_OPTIONS) expect(isHistoryFilter(opt.value)).toBe(true);
    expect(isHistoryFilter("draft")).toBe(false);
    expect(isHistoryFilter(undefined)).toBe(false);
  });
});

describe("submit reason and caption", () => {
  it("labels every submit reason like the teacher recap", () => {
    expect(SUBMIT_REASON_LABEL).toEqual({
      manual: "Dikirim siswa",
      time_up: "Waktu habis",
      focus_violation: "Pelanggaran fokus",
      room_closed: "Room ditutup",
    });
  });

  it("joins subject, teacher and date for a history row", () => {
    expect(
      historyCaption({
        room_id: "r",
        code: "AB7XY2",
        title: "Ulangan",
        subject: { id: "s", name: "IPA" },
        teacher_name: "Bu Ratna",
        result: { status: "not_taken" },
      }),
    ).toBe("IPA · Bu Ratna · –");
  });
});
