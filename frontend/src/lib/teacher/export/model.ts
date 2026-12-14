import type { RoomItem, SchoolLetterhead, TeacherQuestion } from "@/api/client";

import { pdfCanDraw } from "./fonts";

/**
 * Print model of a room's questions (S21, FR-107–FR-113; docs/TRD.md 6.17).
 * Pure data: the PDF and DOCX builders both read this, so the two files
 * always carry the same content.
 */

export type ExportFormat = "pdf" | "docx";
export type SheetColumns = 1 | 2;

export interface ExportOptions {
  columns: SheetColumns;
  withKey: boolean;
}

export interface SheetOption {
  letter: string;
  body: string;
  imageUrl: string | null;
}

export interface SheetQuestion {
  number: number;
  body: string;
  imageUrl: string | null;
  options: SheetOption[];
  /** `inline`: options side by side on one line; `stacked`: one per line. */
  layout: "inline" | "stacked";
}

export interface SheetKeyEntry {
  number: number;
  /** `null`: a draft question without a key yet (printed as a dash). */
  letter: string | null;
}

export interface SheetModel {
  school: {
    name: string;
    /** Address and phone on one line; `null` when both are empty. */
    contactLine: string | null;
    npsnLine: string | null;
    logoUrl: string | null;
  };
  title: string;
  subject: string;
  teacher: string;
  questionCountLabel: string;
  durationLabel: string;
  instruction: string;
  columns: SheetColumns;
  questions: SheetQuestion[];
  /** `null` when the teacher left the answer key out. */
  key: SheetKeyEntry[] | null;
  scoringNote: string;
  footer: string;
  keyFooter: string;
}

/** Fixed wording printed on the sheet (docs/DESIGN_SYSTEM.md 7). */
export const SHEET_TEXT = {
  subject: "Mata Pelajaran",
  teacher: "Guru",
  questionCount: "Jumlah Soal",
  duration: "Waktu",
  date: "Hari, tanggal",
  studentName: "Nama",
  studentClass: "Kelas",
  keyTitle: "KUNCI JAWABAN",
  teacherOnly: "DOKUMEN GURU",
  keyNumber: "No.",
  keyAnswer: "Kunci",
  scoringLabel: "Pedoman penilaian:",
  keyWarning: "Halaman ini hanya untuk guru. Pisahkan dari naskah soal sebelum digandakan.",
  keyFooterPrefix: "Kunci jawaban",
  noKey: "–",
} as const;

export const OPTION_LETTERS = ["A", "B", "C", "D", "E"] as const;

export const PAGE_WORDS = { page: "Halaman", of: "dari" } as const;

export const pageLabel = (page: number, pages: number) =>
  `${PAGE_WORDS.page} ${page} ${PAGE_WORDS.of} ${pages}`;

/** Longest text (in characters) one line of options may share, per layout. */
const INLINE_BUDGET: Record<SheetColumns, number> = { 1: 80, 2: 36 };
/** Room taken by "A. " and the gap to the next option. */
const INLINE_OVERHEAD = 3;
const FOOTER_TITLE_MAX = 70;
const FILE_SLUG_MAX = 60;

const length = (text: string) => [...text].length;

/** Line endings to `\n`, tabs to spaces, invisible marks dropped, trimmed. */
export function cleanText(text: string | null | undefined): string {
  return (text ?? "")
    .replace(/\r\n?/g, "\n")
    .replace(/\t/g, " ")
    .replace(/[\u200b\ufeff]/g, "")
    .trim();
}

const oneLine = (text: string | null | undefined) => cleanText(text).replace(/\s*\n\s*/g, ", ");

function truncate(text: string, max: number): string {
  const chars = [...text];
  return chars.length <= max
    ? text
    : `${chars
        .slice(0, max - 1)
        .join("")
        .trimEnd()}…`;
}

/** "A atau B", "A, B, atau C", ... for the instruction sentence. */
export function letterList(count: number): string {
  const letters = OPTION_LETTERS.slice(0, Math.min(Math.max(count, 2), OPTION_LETTERS.length));
  if (letters.length === 2) return `${letters[0]} atau ${letters[1]}`;
  return `${letters.slice(0, -1).join(", ")}, atau ${letters[letters.length - 1]}`;
}

export function instructionText(maxOptions: number): string {
  return `Pilihlah satu jawaban yang paling tepat dengan memberi tanda silang (X) pada huruf ${letterList(maxOptions)}.`;
}

/**
 * Options go side by side only when every one is a short single line without
 * an image; otherwise one per line (FR-110).
 */
export function optionLayout(
  options: Pick<SheetOption, "body" | "imageUrl">[],
  columns: SheetColumns,
): SheetQuestion["layout"] {
  if (options.length === 0) return "stacked";
  const perOption = Math.floor(INLINE_BUDGET[columns] / options.length) - INLINE_OVERHEAD;
  const fits = options.every(
    (o) => !o.imageUrl && !o.body.includes("\n") && length(o.body) <= perOption,
  );
  return fits ? "inline" : "stacked";
}

const byPosition = <T extends { position: number }>(a: T, b: T) => a.position - b.position;

export interface SheetInput {
  room: Pick<RoomItem, "code" | "title" | "subject" | "duration_minutes">;
  questions: TeacherQuestion[];
  letterhead: SchoolLetterhead;
  teacherName: string;
  options: ExportOptions;
}

export function buildSheetModel({
  room,
  questions,
  letterhead,
  teacherName,
  options,
}: SheetInput): SheetModel {
  const ordered = [...questions].sort(byPosition);
  const title = oneLine(room.title);
  const subject = oneLine(room.subject.name);

  const sheetQuestions: SheetQuestion[] = [];
  const key: SheetKeyEntry[] = [];
  let maxOptions = 0;

  ordered.forEach((question, index) => {
    const number = index + 1;
    const sorted = [...question.options].sort(byPosition).slice(0, OPTION_LETTERS.length);
    maxOptions = Math.max(maxOptions, sorted.length);
    const sheetOptions = sorted.map((option, i) => ({
      letter: OPTION_LETTERS[i] ?? "",
      body: cleanText(option.body),
      imageUrl: option.image_url ?? null,
    }));
    sheetQuestions.push({
      number,
      body: cleanText(question.body),
      imageUrl: question.image_url ?? null,
      options: sheetOptions,
      layout: optionLayout(sheetOptions, options.columns),
    });
    const correct = sorted.findIndex((option) => option.is_correct);
    key.push({ number, letter: correct >= 0 ? (OPTION_LETTERS[correct] ?? null) : null });
  });

  const address = oneLine(letterhead.address);
  const phone = oneLine(letterhead.phone);
  const npsn = oneLine(letterhead.npsn);
  const contact = [address, phone ? `Telp. ${phone}` : ""].filter(Boolean).join(" · ");
  const footer = `${truncate(title, FOOTER_TITLE_MAX)} · ${subject}`;
  const count = sheetQuestions.length;

  return {
    school: {
      name: oneLine(letterhead.name),
      contactLine: contact || null,
      npsnLine: npsn ? `NPSN ${npsn}` : null,
      logoUrl: letterhead.logo_url ?? null,
    },
    title,
    subject,
    teacher: oneLine(teacherName),
    questionCountLabel: `${count} butir pilihan ganda`,
    durationLabel: `${room.duration_minutes} menit`,
    instruction: instructionText(maxOptions || 4),
    columns: options.columns,
    questions: sheetQuestions,
    key: options.withKey ? key : null,
    scoringNote: `nilai = (jumlah jawaban benar ÷ ${count}) × 100.`,
    footer,
    keyFooter: `${SHEET_TEXT.keyFooterPrefix} · ${footer}`,
  };
}

/** Every image the sheet prints, logo first, without duplicates. */
export function sheetImageUrls(model: SheetModel): { logo: string | null; photos: string[] } {
  const photos = new Set<string>();
  for (const question of model.questions) {
    if (question.imageUrl) photos.add(question.imageUrl);
    for (const option of question.options) {
      if (option.imageUrl) photos.add(option.imageUrl);
    }
  }
  return { logo: model.school.logoUrl, photos: [...photos] };
}

/**
 * The key table runs down each of four No./Kunci column pairs (1–5, 6–10,
 * ...), so a teacher reads it like a list.
 */
export const KEY_PAIRS = 4;

export function keyTableRows(key: SheetKeyEntry[]): (SheetKeyEntry | null)[][] {
  const rowCount = Math.ceil(key.length / KEY_PAIRS);
  return Array.from({ length: rowCount }, (_, row) =>
    Array.from({ length: KEY_PAIRS }, (_, pair) => key[pair * rowCount + row] ?? null),
  );
}

/** Questions that still lack a key (possible while the room is a draft). */
export function countMissingKeys(questions: TeacherQuestion[]): number {
  return questions.filter((q) => !q.options.some((o) => o.is_correct)).length;
}

export interface PdfBlock {
  /** Question numbers (1-based, teacher's order) the PDF fonts cannot draw. */
  questions: number[];
  /** Title, subject, teacher name, or letterhead has such characters. */
  header: boolean;
}

/**
 * Where the text uses characters the embedded PDF fonts lack (FR-113).
 * `null` means PDF is fine.
 */
export function pdfBlock(model: SheetModel): PdfBlock | null {
  const header = ![
    model.school.name,
    model.school.contactLine ?? "",
    model.school.npsnLine ?? "",
    model.title,
    model.subject,
    model.teacher,
  ].every(pdfCanDraw);
  const questions = model.questions
    .filter((q) => !pdfCanDraw(q.body) || q.options.some((o) => !pdfCanDraw(o.body)))
    .map((q) => q.number);
  return header || questions.length > 0 ? { questions, header } : null;
}

/** "soal nomor 3, 7", "judul atau kop", or both, for the PDF warning. */
export function pdfBlockPlace(block: PdfBlock): string {
  const parts: string[] = [];
  if (block.questions.length > 0) parts.push(`soal nomor ${block.questions.join(", ")}`);
  if (block.header) parts.push("judul atau kop");
  return parts.join(" dan ");
}

/** `soal-AB7XY2-ulangan-harian-1.pdf` (docs/TRD.md 6.17). */
export function sheetFileName(
  room: Pick<RoomItem, "code" | "title">,
  format: ExportFormat,
): string {
  const slug = room.title
    .normalize("NFKD")
    .replace(/[̀-ͯ]/g, "")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .slice(0, FILE_SLUG_MAX)
    .replace(/^-+|-+$/g, "");
  return `soal-${[room.code, slug].filter(Boolean).join("-")}.${format}`;
}
