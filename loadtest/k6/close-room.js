// Load test "guru menutup room berisi 500 attempt berjalan" (docs/TRD.md 6.7, 9).
// Run on a FRESH `load` seed, separately from exam.js.
//
// 500 students from 15 classes all join the room of class 7A (ADR-06: any
// active student with the code may enter), save a few answers, then the
// room's teacher closes it. Measured: close latency and how long until the
// progress page shows no attempt still running (`close_drain_seconds`).
import { check, sleep } from "k6";
import http from "k6/http";
import exec from "k6/execution";
import { Trend } from "k6/metrics";
import {
  API,
  CLASSES,
  activeRoomsByClass,
  fakeIp,
  headers,
  login,
  parseAttempt,
  pick,
  saveAnswer,
  startAttempt,
  studentName,
} from "./lib.js";

const ATTEMPTS = Number(__ENV.ATTEMPTS || 500);
const JOIN_SECONDS = Number(__ENV.JOIN_SECONDS || 60);
const drain = new Trend("close_drain_seconds");

export const options = {
  setupTimeout: "10m",
  scenarios: {
    join: {
      executor: "per-vu-iterations",
      exec: "join",
      vus: ATTEMPTS,
      iterations: 1,
      maxDuration: `${JOIN_SECONDS + 240}s`,
    },
    close: {
      executor: "per-vu-iterations",
      exec: "closeRoom",
      vus: 1,
      iterations: 1,
      startTime: `${JOIN_SECONDS}s`,
      maxDuration: "5m",
    },
  },
  thresholds: {
    "http_req_failed{name:close}": ["rate==0"],
    "http_req_duration{name:start}": ["p(95)<300"],
    close_drain_seconds: ["max<30"],
    checks: ["rate>0.99"],
  },
};

export function setup() {
  const { byClass, teacherCookies } = activeRoomsByClass();
  const room = byClass[CLASSES[0]];
  if (!room) throw new Error("room Aktif kelas 7A tidak ada; jalankan seed load");
  const students = [];
  for (let i = 0; i < ATTEMPTS; i++) {
    students.push(login(studentName(i).username, fakeIp(i + 1)));
  }
  return { room, teacherCookie: teacherCookies[room.teacher], students };
}

export function join(data) {
  const cookie = data.students[exec.scenario.iterationInTest];
  sleep(Math.random() * (JOIN_SECONDS / 2));
  const res = startAttempt(cookie, data.room.code);
  if (!check(res, { "mulai 200": (r) => r.status === 200 })) return;
  const attempt = parseAttempt(res);
  for (let seq = 1; seq <= 3; seq++) {
    const q = pick(attempt.questions);
    check(saveAnswer(cookie, attempt, q.id, pick(q.options), seq), {
      "autosave 200": (r) => r.status === 200,
    });
    sleep(1 + Math.random() * 3);
  }
  // Stay "in the exam" until the teacher closes the room.
  sleep(JOIN_SECONDS);
}

export function closeRoom(data) {
  const h = headers(data.teacherCookie);
  const res = http.post(`${API}/teacher/rooms/${data.room.id}/close`, null, {
    headers: h,
    tags: { name: "close" },
  });
  check(res, { "tutup 200": (r) => r.status === 200 });
  console.log(`tutup room: ${res.status}, attempts_finalized=${res.json("attempts_finalized")}`);
  const started = Date.now();
  for (let i = 0; i < 120; i++) {
    const p = http.get(`${API}/teacher/rooms/${data.room.id}/progress`, {
      headers: h,
      tags: { name: "progress" },
    });
    if (p.status === 200 && p.json("counts.in_progress") === 0) {
      drain.add((Date.now() - started) / 1000);
      console.log(`semua attempt selesai: ${p.json("counts.submitted")} terkirim`);
      return;
    }
    sleep(1);
  }
  drain.add(999);
}
