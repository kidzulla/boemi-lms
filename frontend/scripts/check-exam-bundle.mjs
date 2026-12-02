// Budget check for the exam page (docs/TRD.md 8): JS + CSS loaded to open
// `/siswa/ujian/$code/kerjakan` must stay under 152 KB gzip, for cheap phones
// on weak signal. Raised from 150 KB in S16 (PM decision 2026-11-28): every
// new route adds its registration to the entry chunk the exam page loads.
//
// Builds once with a Vite manifest into a throwaway folder (the production
// `dist/` stays manifest-free), then sums the gzip size of the entry chunk,
// every route chunk on the way to the exam page, and their static imports +
// CSS. Run: `pnpm size:exam` (also in CI).
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { gzipSync } from "node:zlib";
import path from "node:path";
import { fileURLToPath } from "node:url";

const LIMIT_KB = 152;
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const outDir = path.join(root, "node_modules", ".size-check");

// Route files the router loads to render the exam page.
const ROUTE_CHAIN = [
  "src/routes/__root.tsx",
  "src/routes/_authed.tsx",
  "src/routes/_authed/siswa.tsx",
  "src/routes/_authed/siswa/ujian.$code.kerjakan.tsx",
];

execFileSync(
  process.execPath,
  [
    path.join(root, "node_modules", "vite", "bin", "vite.js"),
    "build",
    "--manifest",
    "--outDir",
    outDir,
    "--emptyOutDir",
    "--logLevel",
    "error",
  ],
  { cwd: root, stdio: "inherit" },
);

const manifest = JSON.parse(readFileSync(path.join(outDir, ".vite", "manifest.json"), "utf8"));
const files = new Set();
const seen = new Set();

function visit(key) {
  if (seen.has(key)) return;
  seen.add(key);
  const chunk = manifest[key];
  if (!chunk) return;
  files.add(chunk.file);
  for (const css of chunk.css ?? []) files.add(css);
  for (const imp of chunk.imports ?? []) visit(imp);
}

const entries = Object.keys(manifest).filter((k) => manifest[k].isEntry);
entries.forEach(visit);
for (const route of ROUTE_CHAIN) {
  const keys = Object.keys(manifest).filter((k) => k === route || k.startsWith(`${route}?`));
  if (route.endsWith("kerjakan.tsx") && keys.length === 0) {
    console.error(`Chunk rute ujian tidak ditemukan di manifest (${route}).`);
    process.exit(1);
  }
  keys.forEach(visit);
}

let total = 0;
const rows = [...files].sort().map((file) => {
  const gz = gzipSync(readFileSync(path.join(outDir, file)), { level: 9 }).length;
  total += gz;
  return { file, kb: (gz / 1024).toFixed(1) };
});
console.table(rows);
const totalKb = total / 1024;
console.log(`Halaman ujian: ${totalKb.toFixed(1)} KB gzip (batas ${LIMIT_KB} KB)`);
if (totalKb >= LIMIT_KB) {
  console.error("Melebihi anggaran ukuran halaman ujian (docs/TRD.md 8).");
  process.exit(1);
}
