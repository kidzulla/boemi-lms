import type { ParticipantStatus } from "@/api/client";
import { formatProgress, formatRemaining, formatScore, participantStatusLabel } from "./format";
import { sortParticipants } from "./report-sort";

const row = (full_name: string, status: ParticipantStatus, score: number | null, cls = "7A") => ({
  full_name,
  status,
  score,
  class: { name: cls },
});

describe("sortParticipants", () => {
  const rows = [
    row("Budi", "submitted", 60),
    row("Ani", "not_started", null, "7B"),
    row("Cici", "submitted", 90),
    row("Dodi", "in_progress", null),
    row("Eka", "submitted", 60),
  ];

  it("sorts scores descending with empty scores last", () => {
    const names = sortParticipants(rows, { key: "score", direction: "desc" }).map(
      (r) => r.full_name,
    );
    expect(names).toEqual(["Cici", "Budi", "Eka", "Ani", "Dodi"]);
  });

  it("keeps empty scores last when ascending", () => {
    const names = sortParticipants(rows, { key: "score", direction: "asc" }).map(
      (r) => r.full_name,
    );
    expect(names).toEqual(["Budi", "Eka", "Cici", "Ani", "Dodi"]);
  });

  it("puts students still working first by status", () => {
    const names = sortParticipants(rows, { key: "status", direction: "asc" }).map(
      (r) => r.full_name,
    );
    expect(names).toEqual(["Dodi", "Ani", "Budi", "Cici", "Eka"]);
  });

  it("sorts by class then name, and by name", () => {
    expect(sortParticipants(rows, { key: "class", direction: "desc" })[0].full_name).toBe("Ani");
    expect(sortParticipants(rows, { key: "name", direction: "desc" })[0].full_name).toBe("Eka");
  });
});

describe("report formatting", () => {
  it("formats scores the Indonesian way", () => {
    expect(formatScore(78.5)).toBe("78,5");
    expect(formatScore(80)).toBe("80");
    expect(formatScore(null)).toBe("–");
  });

  it("counts remaining time down from the server value", () => {
    expect(formatRemaining(600)).toBe("10:00");
    expect(formatRemaining(600, 30_000)).toBe("09:30");
    expect(formatRemaining(5, 60_000)).toBe("00:00");
    expect(formatRemaining(null)).toBe("–");
  });

  it("labels not started as not taken once the room is closed", () => {
    expect(participantStatusLabel("not_started", "active")).toBe("Belum mulai");
    expect(participantStatusLabel("not_started", "closed")).toBe("Tidak mengerjakan");
    expect(participantStatusLabel("in_progress", "active")).toBe("Sedang mengerjakan");
    expect(participantStatusLabel("submitted", "closed")).toBe("Sudah mengirim");
  });

  it("shows progress against all participants", () => {
    expect(formatProgress({ started: 4, submitted: 3, expected: 3, participants: 5 })).toBe(
      "3/5 mengirim",
    );
    expect(formatProgress({ started: 4, submitted: 3, expected: null, participants: 4 })).toBe(
      "3 mengirim",
    );
  });
});
