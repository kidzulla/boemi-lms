// Load test "1.000 siswa ujian bersamaan" (docs/TRD.md 8–9) on the `load` seed.
//
// Scenarios (run together):
//   exam           STUDENTS − PEAK_STUDENTS students, one VU each: everyone clicks
//                  "Mulai" within START_WINDOW seconds (≈ 100 req/s spike), then
//                  autosaves every 30–90 s for EXAM_MINUTES, then submits.
//   autosave_peak  PEAK_STUDENTS other students together autosave ≈ PEAK_RATE req/s for
//                  PEAK_MINUTES, so total autosave load reaches ≈ 150 req/s.
//   teachers       4 teachers poll the progress page of each room every 30 s (FR-40).
//   monitors       MONITORS dashboards (S13, ADR-16) each hold one SSE stream for 3
//                  rooms (`GET /monitor/events?codes=`) for the whole exam and reconnect
//                  every MONITOR_HOLD seconds like a real dashboard. The `load` seed
//                  has no proctor accounts, so they log in as the 4 teachers (teachers
//                  use the same monitor mode, FR-63); every login is its own session.
//                  k6 has no SSE client: a stream is "ok" when it stays open until the
//                  client timeout (k6 error 1050) instead of being refused (429/401).
//                  Event latency (≤ 2 s, FR-59) is covered by the E2E test, not here.
//
// Thresholds = targets in TRD 8. Run instructions: loadtest/README.md.
import { check, sleep } from "k6";
import http from "k6/http";
import exec from "k6/execution";
import { Rate } from "k6/metrics";
import {
  API,
  activeRoomsByClass,
  TEACHERS,
  fakeIp,
  headers,
  login,
  parseAttempt,
  pick,
  saveAnswer,
  startAttempt,
  studentName,
  submitAttempt,
} from "./lib.js";

const STUDENTS = Number(__ENV.STUDENTS || 1000);
const PEAK_STUDENTS = Number(__ENV.PEAK_STUDENTS || 100);
const NORMAL = STUDENTS - PEAK_STUDENTS;
const START_WINDOW = Number(__ENV.START_WINDOW || 9);
const EXAM_MINUTES = Number(__ENV.EXAM_MINUTES || 10);
const PEAK_RATE = Number(__ENV.PEAK_RATE || 135);
const PEAK_MINUTES = Number(__ENV.PEAK_MINUTES || 5);
const SAVE_MIN = Number(__ENV.SAVE_MIN_SECONDS || 30);
const SAVE_MAX = Number(__ENV.SAVE_MAX_SECONDS || 90);
const MONITORS = Number(__ENV.MONITORS || 50);
const MONITOR_ROOMS = Number(__ENV.MONITOR_ROOMS || 3);
const MONITOR_HOLD = Number(__ENV.MONITOR_HOLD || 120);

/** Share of monitor connections that stayed open (not refused). */
const monitorStreamOk = new Rate("monitor_stream_ok");

export const options = {
  setupTimeout: "15m",
  scenarios: {
    exam: {
      executor: "per-vu-iterations",
      exec: "exam",
      vus: NORMAL,
      iterations: 1,
      maxDuration: `${EXAM_MINUTES + 5}m`,
    },
    autosave_peak: {
      executor: "per-vu-iterations",
      exec: "autosavePeak",
      vus: PEAK_STUDENTS,
      iterations: 1,
      startTime: "1m",
      maxDuration: `${PEAK_MINUTES + 2}m`,
    },
    teachers: {
      executor: "constant-vus",
      exec: "teachers",
      vus: 4,
      duration: `${EXAM_MINUTES}m`,
    },
    ...(MONITORS > 0
      ? {
          monitors: {
            executor: "per-vu-iterations",
            exec: "monitors",
            vus: MONITORS,
            iterations: 1,
            maxDuration: `${EXAM_MINUTES + 5}m`,
          },
        }
      : {}),
  },
  thresholds: {
    "http_req_duration{name:autosave}": ["p(95)<100"],
    "http_req_duration{name:start}": ["p(95)<300"],
    "http_req_duration{name:submit}": ["p(95)<300"],
    "http_req_failed{name:autosave}": ["rate<0.01"],
    "http_req_failed{name:start}": ["rate<0.01"],
    "http_req_failed{name:submit}": ["rate<0.01"],
    "http_req_duration{name:progress}": ["p(95)<500"],
    checks: ["rate>0.99"],
    ...(MONITORS > 0 ? { monitor_stream_ok: ["rate>0.99"] } : {}),
  },
};

export function setup() {
  const { byClass, teacherCookies } = activeRoomsByClass();
  const students = [];
  for (let i = 0; i < STUDENTS; i++) {
    const s = studentName(i);
    const room = byClass[s.cls];
    if (!room) throw new Error(`room Aktif untuk kelas ${s.cls} tidak ada; jalankan seed load`);
    students.push({ cookie: login(s.username, fakeIp(i + 1)), code: room.code });
  }
  const rooms = {};
  Object.values(byClass).forEach((r) => {
    (rooms[r.teacher] = rooms[r.teacher] || []).push(r.id);
  });
  // Monitor i watches MONITOR_ROOMS consecutive rooms, so every room has listeners.
  const codes = Object.values(byClass).map((r) => r.code);
  const monitors = [];
  for (let i = 0; i < MONITORS; i++) {
    const watched = [];
    for (let k = 0; k < MONITOR_ROOMS; k++) watched.push(codes[(i * MONITOR_ROOMS + k) % codes.length]);
    const teacher = TEACHERS[i % TEACHERS.length];
    monitors.push({ cookie: login(teacher, fakeIp(50000 + i)), codes: watched.join(",") });
  }
  return { students, teacherCookies, rooms, monitors };
}

function begin(student) {
  const res = startAttempt(student.cookie, student.code);
  check(res, { "mulai 200": (r) => r.status === 200 });
  return res.status === 200 ? parseAttempt(res) : null;
}

function saveRandom(student, attempt, seq) {
  const q = pick(attempt.questions);
  const res = saveAnswer(student.cookie, attempt, q.id, pick(q.options), seq);
  check(res, { "autosave 200": (r) => r.status === 200 });
}

export function exam(data) {
  // per-vu-iterations with 1 iteration: iterationInTest is 0…NORMAL-1, unique.
  const student = data.students[exec.scenario.iterationInTest];
  sleep(Math.random() * START_WINDOW);
  const attempt = begin(student);
  if (!attempt) return;
  const end = Date.now() + EXAM_MINUTES * 60 * 1000;
  let seq = 0;
  while (Date.now() < end) {
    sleep(SAVE_MIN + Math.random() * (SAVE_MAX - SAVE_MIN));
    seq += 1;
    saveRandom(student, attempt, seq);
  }
  const res = submitAttempt(student.cookie, attempt);
  check(res, { "kirim 200": (r) => r.status === 200 });
}

// One VU = one student (iterationInTest is unique per VU here), each saving
// every PEAK_STUDENTS / PEAK_RATE seconds: together ≈ PEAK_RATE req/s.
export function autosavePeak(data) {
  const student = data.students[NORMAL + exec.scenario.iterationInTest];
  const attempt = begin(student);
  if (!attempt) return;
  const pause = PEAK_STUDENTS / PEAK_RATE;
  const end = Date.now() + PEAK_MINUTES * 60 * 1000;
  sleep(Math.random() * pause);
  let seq = 0;
  while (Date.now() < end) {
    seq += 1;
    saveRandom(student, attempt, seq);
    sleep(pause);
  }
}

export function teachers(data) {
  const names = Object.keys(data.teacherCookies);
  const teacher = names[(exec.vu.idInTest - 1) % names.length];
  for (const roomId of data.rooms[teacher] || []) {
    const res = http.get(`${API}/teacher/rooms/${roomId}/progress`, {
      headers: headers(data.teacherCookies[teacher]),
      tags: { name: "progress" },
    });
    check(res, { "progres 200": (r) => r.status === 200 });
  }
  sleep(30);
}

// One dashboard: one stream for its rooms during the whole exam (S13).
export function monitors(data) {
  const monitor = data.monitors[exec.scenario.iterationInTest];
  const end = Date.now() + EXAM_MINUTES * 60 * 1000;
  while (Date.now() < end) {
    const hold = Math.min(MONITOR_HOLD, Math.max(1, (end - Date.now()) / 1000));
    const res = http.get(`${API}/monitor/events?codes=${monitor.codes}`, {
      headers: headers(monitor.cookie, { Accept: "text/event-stream" }),
      timeout: `${Math.ceil(hold)}s`,
      tags: { name: "monitor_events" },
    });
    // 1050 = request timeout: the stream stayed open for `hold` seconds.
    const open = res.error_code === 1050 || res.status === 200;
    monitorStreamOk.add(open);
    if (!open) sleep(10); // refused (429 when MONITOR_MAX_STREAMS is full): poll like the client
  }
}
