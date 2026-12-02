// Shared helpers for the Boemi LMS k6 load tests (docs/TRD.md 8–9, seed profile `load`).
import http from "k6/http";
import { check, fail } from "k6";

export const BASE_URL = (__ENV.BASE_URL || "http://app:8080").replace(/\/$/, "");
export const API = `${BASE_URL}/api/v1`;
export const PASSWORD = __ENV.PASSWORD || "boemi-dev";
export const TEACHERS = ["guru.mtk", "guru.ipa", "guru.bindo", "guru.bing"];

// Seed `load`: 30 classes 7A…7J, 8A…8J, 9A…9J, 34 students each; room i targets class i.
export const CLASSES = Array.from(
  { length: 30 },
  (_, i) => `${7 + Math.floor(i / 10)}${String.fromCharCode(65 + (i % 10))}`,
);
export const PER_CLASS = 34;

export function studentName(index) {
  const cls = CLASSES[Math.floor(index / PER_CLASS) % CLASSES.length];
  const n = (index % PER_CLASS) + 1;
  return { username: `siswa.${cls.toLowerCase()}.${String(n).padStart(2, "0")}`, cls };
}

// The app can rate-limit login per client IP (LOGIN_RATE_LIMIT_PER_MINUTE,
// off by default since S9). The load test talks to
// `app:8080` directly inside the Docker network, so each simulated student
// gets its own address in X-Forwarded-For, as students on different phones
// would. (Behind Caddy the header is overwritten with the real peer IP.)
export function fakeIp(index) {
  return `10.${(index >> 16) & 255}.${(index >> 8) & 255}.${index & 255}`;
}

export function headers(cookie, extra = {}) {
  return Object.assign(
    {
      "Content-Type": "application/json",
      "X-Requested-With": "boemi-k6",
      Cookie: `boemi_session=${cookie}`,
    },
    extra,
  );
}

export function login(username, ip) {
  const res = http.post(`${API}/auth/login`, JSON.stringify({ username, password: PASSWORD }), {
    headers: {
      "Content-Type": "application/json",
      "X-Requested-With": "boemi-k6",
      "X-Forwarded-For": ip,
    },
    tags: { name: "login" },
  });
  if (!check(res, { "login 200": (r) => r.status === 200 })) {
    fail(`login ${username} gagal: ${res.status} ${res.body}`);
  }
  const c = res.cookies.boemi_session;
  if (!c || !c.length) fail(`login ${username}: cookie sesi tidak ada`);
  return c[0].value;
}

// Map class name → active room {id, code} by listing every teacher's rooms.
export function activeRoomsByClass() {
  const byClass = {};
  const teacherCookies = {};
  TEACHERS.forEach((t, i) => {
    const cookie = login(t, fakeIp(60000 + i));
    teacherCookies[t] = cookie;
    const res = http.get(`${API}/teacher/rooms?status=active&per_page=100`, {
      headers: headers(cookie),
      tags: { name: "teacher_rooms" },
    });
    check(res, { "rooms 200": (r) => r.status === 200 });
    for (const room of res.json("items") || []) {
      for (const cls of room.target_classes) {
        byClass[cls.name] = { id: room.id, code: room.code, teacher: t };
      }
    }
  });
  return { byClass, teacherCookies };
}

export function startAttempt(cookie, code) {
  return http.post(`${API}/student/rooms/${code}/attempt`, null, {
    headers: headers(cookie),
    tags: { name: "start" },
  });
}

export function saveAnswer(cookie, attempt, question, option, seq) {
  return http.put(
    `${API}/student/attempts/${attempt.id}/answers/${question}`,
    JSON.stringify({ option_id: option, client_seq: seq }),
    { headers: headers(cookie, { "X-Attempt-Session": attempt.session }), tags: { name: "autosave" } },
  );
}

export function submitAttempt(cookie, attempt) {
  return http.post(`${API}/student/attempts/${attempt.id}/submit`, null, {
    headers: headers(cookie, { "X-Attempt-Session": attempt.session }),
    tags: { name: "submit" },
  });
}

export function parseAttempt(res) {
  const body = res.json();
  return {
    id: body.attempt_id,
    session: body.session_id,
    questions: body.questions.map((q) => ({ id: q.id, options: q.options.map((o) => o.id) })),
  };
}

export function pick(list) {
  return list[Math.floor(Math.random() * list.length)];
}
