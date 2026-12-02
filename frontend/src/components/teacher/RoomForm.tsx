import { Info } from "lucide-react";
import { useEffect, useId, useMemo, useRef, useState, type FormEvent } from "react";

import type { CreateRoomRequest, RoomItem, TeacherAssignment } from "@/api/client";
import { Banner } from "@/components/ui/banner";
import { Button } from "@/components/ui/button";
import { NumberField } from "@/components/ui/number-field";
import { NumberStepper } from "@/components/ui/number-stepper";
import { Select } from "@/components/ui/select";
import { TextField } from "@/components/ui/text-field";
import { DEFAULT_FOCUS_LIMIT, FOCUS_LIMIT_MAX, FOCUS_LIMIT_MIN } from "@/lib/teacher";
import { ClassMultiSelect } from "./ClassMultiSelect";
import { DateRangePicker } from "./DateRangePicker";

/** Default stabil supaya efek sinkronisasi error tidak memicu render berulang. */
const NO_ERRORS: Record<string, string> = {};

export const DURATION_MIN = 5;
export const DURATION_MAX = 240;
export const DEFAULT_DURATION = 60;
/** `rooms.opening_text` (migrasi 0007). */
export const OPENING_MAX = 1000;

export const CLASS_HINT =
  "Berisi kelas yang diampu, boleh lebih dari satu. Kelas hanya label untuk progres, rekap, dan status Tidak mengerjakan; siswa dari kelas mana pun yang punya Room ID tetap bisa masuk.";
export const SCHEDULE_HINT =
  "Tanggal mulai dan tutup hanya penanda. Room tetap diaktifkan dan ditutup manual.";
export const OPENING_HINT =
  "Penjelasan untuk siswa. Tampil di halaman pembukaan bersama nama room, mata pelajaran, kelas, dan jadwal, sebelum siswa klik Mulai.";

export const FOCUS_LIMIT_HINT =
  "2–10 kali, bawaan 2. Pelanggaran dihitung saat siswa pindah tab atau keluar dari halaman ujian lebih dari 2 detik. Setelah room aktif, batas hanya bisa dinaikkan.";

const COUNT = new Intl.NumberFormat("id-ID");

export interface RoomFormProps {
  /** Mapel + kelas yang diampu guru (`GET /teacher/assignments`). */
  assignments: TeacherAssignment[];
  /** Room yang diubah; kosong untuk room baru. */
  initial?: RoomItem;
  onSubmit: (body: CreateRoomRequest) => void | Promise<unknown>;
  onCancel?: () => void;
  submitting?: boolean;
  /** Error per field dari server. */
  serverErrors?: Record<string, string>;
  submitLabel?: string;
}

interface Values {
  title: string;
  subject_id: string;
  target_class_ids: string[];
  start_label_at: string | null;
  end_label_at: string | null;
  duration_minutes: number | null;
  opening_text: string;
  shuffle_questions: boolean;
  shuffle_options: boolean;
  max_focus_violations: number;
}

function fromRoom(room: RoomItem | undefined, firstSubject: string | undefined): Values {
  return {
    title: room?.title ?? "",
    subject_id: room?.subject.id ?? firstSubject ?? "",
    target_class_ids: room?.target_classes.map((c) => c.id) ?? [],
    start_label_at: room?.start_label_at ?? null,
    end_label_at: room?.end_label_at ?? null,
    duration_minutes: room?.duration_minutes ?? DEFAULT_DURATION,
    opening_text: room?.opening_text ?? "",
    shuffle_questions: room?.shuffle_questions ?? false,
    shuffle_options: room?.shuffle_options ?? false,
    max_focus_violations: room?.max_focus_violations ?? DEFAULT_FOCUS_LIMIT,
  };
}

function Divider() {
  return <hr className="border-border" />;
}

function ToggleRow({
  id,
  title,
  description,
  checked,
  onChange,
}: {
  id: string;
  title: string;
  description: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
}) {
  return (
    <label htmlFor={id} className="flex min-h-12 cursor-pointer items-center justify-between gap-4">
      <span className="flex flex-col gap-0.5">
        <span className="text-sm font-semibold text-text">{title}</span>
        <span id={`${id}-desc`} className="text-xs text-text-muted">
          {description}
        </span>
      </span>
      <span className="relative inline-flex shrink-0 items-center">
        <input
          id={id}
          type="checkbox"
          role="switch"
          aria-describedby={`${id}-desc`}
          checked={checked}
          onChange={(e) => onChange(e.target.checked)}
          className="peer sr-only"
        />
        <span
          aria-hidden="true"
          className="h-6 w-11 rounded-full border border-neutral-500 bg-neutral-100 transition-colors peer-checked:border-primary-600 peer-checked:bg-primary-600 peer-focus-visible:ring-2 peer-focus-visible:ring-primary-500 peer-focus-visible:ring-offset-2"
        />
        <span
          aria-hidden="true"
          className="absolute left-1 size-4 rounded-full bg-surface shadow-card transition-transform peer-checked:translate-x-5"
        />
      </span>
    </label>
  );
}

/**
 * Form buat/ubah room (desain 03; FR-01–FR-04): mapel dibatasi guru pengampu,
 * kelas sasaran opsional (ADR-06) lewat `ClassMultiSelect`, jadwal penanda
 * lewat `DateRangePicker` (FR-02), durasi 5–240 menit (ADR-07), Pembukaan
 * untuk siswa (maks 1.000 karakter), pengacakan, dan batas pelanggaran fokus
 * 2–10 (FR-68, ADR-19).
 */
export function RoomForm({
  assignments,
  initial,
  onSubmit,
  onCancel,
  submitting = false,
  serverErrors = NO_ERRORS,
  submitLabel,
}: RoomFormProps) {
  const id = useId();
  const titleRef = useRef<HTMLInputElement>(null);
  const [values, setValues] = useState<Values>(() => fromRoom(initial, assignments[0]?.subject.id));
  const [errors, setErrors] = useState<Record<string, string>>({});
  useEffect(() => setErrors(serverErrors), [serverErrors]);

  const subjectOptions = useMemo(
    () => assignments.map((a) => ({ value: a.subject.id, label: a.subject.name })),
    [assignments],
  );
  const classes = useMemo(
    () => assignments.find((a) => a.subject.id === values.subject_id)?.classes ?? [],
    [assignments, values.subject_id],
  );
  const noAssignments = assignments.length === 0;

  const clear = (...keys: string[]) =>
    setErrors((e) => {
      const next = { ...e };
      for (const k of keys) delete next[k];
      return next;
    });

  const set = <K extends keyof Values>(key: K, value: Values[K]) => {
    setValues((v) => ({ ...v, [key]: value }));
    clear(key);
  };

  const changeSubject = (subjectId: string) => {
    const allowed = new Set(
      assignments.find((a) => a.subject.id === subjectId)?.classes.map((c) => c.id) ?? [],
    );
    setValues((v) => ({
      ...v,
      subject_id: subjectId,
      target_class_ids: v.target_class_ids.filter((c) => allowed.has(c)),
    }));
    clear("subject_id", "target_class_ids");
  };

  const validate = (): Record<string, string> => {
    const next: Record<string, string> = {};
    if (values.title.trim() === "") next.title = "Wajib diisi";
    if (values.subject_id === "") next.subject_id = "Pilih mata pelajaran yang kamu ampu.";
    const d = values.duration_minutes;
    if (d === null || !Number.isInteger(d) || d < DURATION_MIN || d > DURATION_MAX) {
      next.duration_minutes = `Durasi ${DURATION_MIN}–${DURATION_MAX} menit`;
    }
    if ([...values.opening_text.trim()].length > OPENING_MAX) {
      next.opening_text = "Maksimal 1.000 karakter";
    }
    return next;
  };

  const submit = (e: FormEvent) => {
    e.preventDefault();
    const next = validate();
    setErrors(next);
    if (Object.keys(next).length > 0) {
      if (next.title) titleRef.current?.focus();
      return;
    }
    const opening = values.opening_text.trim();
    void onSubmit({
      title: values.title.trim(),
      subject_id: values.subject_id,
      target_class_ids: values.target_class_ids,
      start_label_at: values.start_label_at,
      end_label_at: values.end_label_at,
      duration_minutes: values.duration_minutes ?? DEFAULT_DURATION,
      opening_text: opening === "" ? null : opening,
      shuffle_questions: values.shuffle_questions,
      shuffle_options: values.shuffle_options,
      max_focus_violations: values.max_focus_violations,
    });
  };

  const shown = { ...serverErrors, ...errors };
  const scheduleError = shown.end_label_at ?? shown.start_label_at;
  const openingCount = [...values.opening_text].length;

  return (
    <form onSubmit={submit} noValidate className="flex flex-col gap-5" aria-busy={submitting}>
      {noAssignments ? (
        <Banner variant="warning" title="Belum ada mata pelajaran yang kamu ampu">
          Minta super admin mengatur guru pengampu dulu sebelum membuat room.
        </Banner>
      ) : null}

      <fieldset disabled={submitting} className="grid gap-4 sm:grid-cols-2">
        <div className="sm:col-span-2">
          <TextField
            ref={titleRef}
            id={`${id}-title`}
            label="Nama ujian"
            value={values.title}
            onChange={(e) => set("title", e.target.value)}
            error={shown.title}
            maxLength={200}
            placeholder="mis. Kuis Sistem Pencernaan"
          />
        </div>
        <Select
          id={`${id}-subject`}
          label="Mata pelajaran"
          value={values.subject_id || undefined}
          onValueChange={changeSubject}
          options={subjectOptions}
          placeholder="Pilih mata pelajaran"
          error={shown.subject_id}
          disabled={submitting || noAssignments}
          hint="Hanya mata pelajaran yang diampu."
        />
        <ClassMultiSelect
          id={`${id}-classes`}
          label="Kelas sasaran (opsional)"
          classes={classes}
          value={values.target_class_ids}
          onChange={(ids) => set("target_class_ids", ids)}
          error={shown.target_class_ids}
          hint={CLASS_HINT}
          disabled={submitting}
        />
        <div className="flex flex-col gap-2 sm:col-span-2">
          <DateRangePicker
            id={`${id}-schedule`}
            label="Jadwal mulai – tutup"
            start={values.start_label_at}
            end={values.end_label_at}
            onChange={(v) => {
              setValues((cur) => ({ ...cur, ...v }));
              clear("start_label_at", "end_label_at");
            }}
            error={scheduleError}
            disabled={submitting}
          />
          <p className="flex items-start gap-2 text-sm text-text-muted">
            <Info className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
            {SCHEDULE_HINT}
          </p>
        </div>
        <NumberField
          id={`${id}-duration`}
          label="Durasi (menit)"
          value={values.duration_minutes}
          onChange={(v) => set("duration_minutes", v)}
          min={DURATION_MIN}
          max={DURATION_MAX}
          step={5}
          error={shown.duration_minutes}
          hint={`${DURATION_MIN}–${DURATION_MAX} menit, dihitung per siswa sejak klik Mulai.`}
        />
      </fieldset>

      <Divider />

      <fieldset disabled={submitting} className="flex flex-col gap-1">
        <div className="flex flex-wrap items-baseline justify-between gap-2">
          <label htmlFor={`${id}-opening`} className="text-base font-semibold text-text">
            Pembukaan
          </label>
          <span className="text-xs tabular-nums text-text-muted" aria-live="polite">
            {COUNT.format(openingCount)} / 1.000 karakter
          </span>
        </div>
        <p id={`${id}-opening-hint`} className="mb-1 text-sm text-text-muted">
          {OPENING_HINT}
        </p>
        <textarea
          id={`${id}-opening`}
          rows={4}
          maxLength={OPENING_MAX}
          value={values.opening_text}
          onChange={(e) => set("opening_text", e.target.value)}
          aria-describedby={shown.opening_text ? `${id}-opening-error` : `${id}-opening-hint`}
          aria-invalid={shown.opening_text ? true : undefined}
          placeholder="mis. Baca setiap soal dengan teliti. Selamat mengerjakan."
          className={
            "min-h-24 rounded-md border bg-surface px-3 py-2 text-base text-text placeholder:text-text-muted disabled:cursor-not-allowed disabled:bg-surface-muted " +
            (shown.opening_text ? "border-danger-600" : "border-border")
          }
        />
        {shown.opening_text ? (
          <p id={`${id}-opening-error`} role="alert" className="text-sm text-danger-600">
            {shown.opening_text}
          </p>
        ) : null}
      </fieldset>

      <Divider />

      <fieldset disabled={submitting}>
        <legend className="mb-3 text-base font-semibold text-text">Pengacakan</legend>
        <div className="flex flex-col">
          <ToggleRow
            id={`${id}-shuffle-q`}
            title="Acak urutan soal"
            description="Setiap siswa mendapat urutan soal berbeda."
            checked={values.shuffle_questions}
            onChange={(v) => set("shuffle_questions", v)}
          />
          <hr className="my-2 border-border" />
          <ToggleRow
            id={`${id}-shuffle-o`}
            title="Acak urutan opsi jawaban"
            description="Opsi A–E diacak untuk tiap siswa."
            checked={values.shuffle_options}
            onChange={(v) => set("shuffle_options", v)}
          />
        </div>
      </fieldset>

      <Divider />

      <fieldset disabled={submitting}>
        <legend className="mb-3 text-base font-semibold text-text">Mode fokus</legend>
        <div className="flex min-h-12 items-center justify-between gap-4">
          <span className="flex flex-col gap-0.5">
            <span className="text-sm font-semibold text-text">Batas pelanggaran fokus</span>
            <span id={`${id}-focus-desc`} className="text-xs text-text-muted">
              Jawaban siswa dikirim otomatis pada pelanggaran ke-{values.max_focus_violations}.
            </span>
          </span>
          <NumberStepper
            id={`${id}-focus`}
            label="Batas pelanggaran fokus"
            value={values.max_focus_violations}
            onChange={(v) => set("max_focus_violations", v)}
            min={FOCUS_LIMIT_MIN}
            max={FOCUS_LIMIT_MAX}
            disabled={submitting}
            describedBy={shown.max_focus_violations ? `${id}-focus-error` : `${id}-focus-desc`}
            invalid={Boolean(shown.max_focus_violations)}
          />
        </div>
        {shown.max_focus_violations ? (
          <p id={`${id}-focus-error`} role="alert" className="text-sm text-danger-600">
            {shown.max_focus_violations}
          </p>
        ) : null}
        <p className="mt-2 flex items-start gap-2 text-sm text-text-muted">
          <Info className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
          {FOCUS_LIMIT_HINT}
        </p>
      </fieldset>

      <Divider />

      <div className="flex flex-col-reverse gap-2 sm:flex-row sm:justify-end">
        {onCancel ? (
          <Button type="button" variant="secondary" disabled={submitting} onClick={onCancel}>
            Batal
          </Button>
        ) : null}
        <Button type="submit" loading={submitting} disabled={noAssignments}>
          {submitLabel ?? (initial ? "Simpan perubahan" : "Simpan dan tulis soal")}
        </Button>
      </div>
    </form>
  );
}
