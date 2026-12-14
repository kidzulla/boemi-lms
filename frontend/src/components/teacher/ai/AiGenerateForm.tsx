import { useEffect, useState, type FormEvent } from "react";

import { Banner } from "@/components/ui/banner";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { NumberField } from "@/components/ui/number-field";
import { NumberStepper } from "@/components/ui/number-stepper";
import { SegmentedControl } from "@/components/ui/segmented-control";
import { Select } from "@/components/ui/select";
import { SuggestionChip } from "@/components/ui/suggestion-chip";
import { TextareaField } from "@/components/ui/textarea";
import { firstErrorField } from "@/lib/admin/errors";
import {
  AI_DATA_NOTE,
  AI_FIGURES_LABEL,
  AI_FIGURES_NOTE,
  AI_FORM_TITLE,
  AI_SUBMIT_LABEL,
  AI_TOPIC_PLACEHOLDER,
  DIFFICULTY_OPTIONS,
  FORM_FIELD_ORDER,
  GRADE_OPTIONS,
  OPTION_COUNT_MAX,
  OPTION_COUNT_MIN,
  TOPIC_MAX,
  maxQuestionCount,
  validateForm,
  type AiFormValues,
} from "@/lib/teacher";

/** Pesan di atas form: topik tidak relevan (dengan saran) atau penolakan saat kirim. */
export interface AiFormNotice {
  variant: "danger" | "warning";
  text: string;
  /** Saran topik dari cek relevansi; diklik untuk mengisi Bab atau subbab. */
  suggestions?: string[];
}

export interface AiGenerateFormProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /** Isian awal: saran server, atau isian lama (Ubah topik, Coba lagi). */
  initial: AiFormValues;
  subjects: string[];
  remaining: number;
  dailyLimit: number;
  /** Sisa soal yang masih muat di room. */
  capacity: number;
  /** Batas soal sekali buat yang diatur sekolah. */
  questionLimit: number;
  /** Sekolah mengizinkan gambar soal (S20): pilihan "Sertakan gambar bila perlu" tampil. */
  figuresAvailable?: boolean;
  gradeHint?: string;
  subjectHint?: string;
  notice?: AiFormNotice;
  /** Galat per field dari server (`VALIDATION_ERROR`). */
  serverErrors?: Record<string, string>;
  submitting?: boolean;
  onSubmit: (values: AiFormValues) => void;
}

const FIELD_ID: Record<string, string> = {
  grade: "ai-grade",
  subject: "ai-subject",
  topic: "ai-topic",
  option_count: "ai-option-count",
  question_count: "ai-question-count",
};

/**
 * Form "Buat soal dengan AI": dialog di desktop, sheet bawah di HP (pola
 * `ImageUploadSheet`). State: terisi otomatis, kosong, galat validasi, room
 * hampir penuh, topik tidak relevan dengan saran, ditolak saat kirim, dan
 * pilihan gambar soal (tampil hanya bila sekolah mengizinkannya, S20).
 * Isian guru dikirim ke induk apa adanya; induk menyimpannya untuk dibuka lagi.
 */
export function AiGenerateForm({
  open,
  onOpenChange,
  initial,
  subjects,
  remaining,
  dailyLimit,
  capacity,
  questionLimit,
  figuresAvailable = false,
  gradeHint,
  subjectHint,
  notice,
  serverErrors = {},
  submitting = false,
  onSubmit,
}: AiGenerateFormProps) {
  const [values, setValues] = useState(initial);
  const [clientErrors, setClientErrors] = useState<Record<string, string>>({});
  const errors = { ...serverErrors, ...clientErrors };
  const max = maxQuestionCount(capacity, questionLimit);
  const set = <K extends keyof AiFormValues>(key: K, value: AiFormValues[K]) =>
    setValues((current) => ({ ...current, [key]: value }));

  // Fokus awal ke field pertama yang masih kosong (biasanya Bab atau subbab).
  useEffect(() => {
    if (!open) return;
    const first = values.grade === null ? "grade" : values.subject ? "topic" : "subject";
    const frame = requestAnimationFrame(() => document.getElementById(FIELD_ID[first])?.focus());
    return () => cancelAnimationFrame(frame);
    // Hanya saat form dibuka.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open]);

  const submit = (event: FormEvent) => {
    event.preventDefault();
    const found = validateForm(values, subjects, capacity, questionLimit);
    setClientErrors(found);
    const first = firstErrorField(found, FORM_FIELD_ORDER);
    if (first) {
      document.getElementById(FIELD_ID[first] ?? "")?.focus();
      return;
    }
    // Isian lama bisa berasal dari saat gambar masih diizinkan sekolah.
    onSubmit({ ...values, includeFigures: figuresAvailable && values.includeFigures });
  };

  const topicLength = [...values.topic.trim()].length;
  return (
    <Dialog open={open} onOpenChange={(next) => (submitting ? undefined : onOpenChange(next))}>
      <DialogContent
        size="lg"
        hideClose={submitting}
        className="max-md:bottom-0 max-md:top-auto max-md:w-full max-md:max-w-none max-md:translate-y-0 max-md:rounded-b-none max-md:px-4 max-md:pb-4"
      >
        <span
          aria-hidden="true"
          className="-mb-2 -mt-2 h-1 w-10 self-center rounded-full bg-neutral-300 md:hidden"
        />
        <DialogHeader>
          <DialogTitle>{AI_FORM_TITLE}</DialogTitle>
          <DialogDescription>
            Sisa {remaining} dari {dailyLimit} hari ini · Room ini masih bisa menampung {capacity}{" "}
            soal.
          </DialogDescription>
        </DialogHeader>

        {notice ? (
          <Banner variant={notice.variant}>
            <p className="whitespace-pre-wrap wrap-anywhere">{notice.text}</p>
            {notice.suggestions && notice.suggestions.length > 0 ? (
              <div className="mt-2 flex flex-col gap-2">
                <span className="text-sm font-medium text-text">Pakai saran</span>
                <div className="flex flex-wrap gap-2">
                  {notice.suggestions.map((suggestion) => (
                    <SuggestionChip
                      key={suggestion}
                      label={suggestion}
                      onPick={(label) => set("topic", label.slice(0, TOPIC_MAX))}
                    />
                  ))}
                </div>
              </div>
            ) : null}
          </Banner>
        ) : null}

        <form className="flex flex-col gap-4" onSubmit={submit} noValidate>
          <div className="grid gap-4 md:grid-cols-2">
            <Select
              id={FIELD_ID.grade ?? "ai-grade"}
              label="Kelas"
              placeholder="Pilih kelas"
              value={values.grade === null ? undefined : String(values.grade)}
              onValueChange={(value) => set("grade", Number(value))}
              options={GRADE_OPTIONS}
              error={errors.grade}
              hint={gradeHint}
              disabled={submitting}
            />
            <Select
              id={FIELD_ID.subject ?? "ai-subject"}
              label="Mata pelajaran"
              placeholder="Pilih mata pelajaran"
              value={values.subject || undefined}
              onValueChange={(value) => set("subject", value)}
              options={subjects.map((subject) => ({ value: subject, label: subject }))}
              error={errors.subject}
              hint={subjectHint}
              disabled={submitting}
            />
          </div>
          <TextareaField
            id={FIELD_ID.topic ?? "ai-topic"}
            label="Bab atau subbab"
            placeholder={AI_TOPIC_PLACEHOLDER}
            value={values.topic}
            onChange={(event) => set("topic", event.target.value)}
            error={errors.topic}
            counter={`${topicLength} / ${TOPIC_MAX}`}
            disabled={submitting}
          />
          <div className="flex flex-col gap-1">
            <span className="text-sm font-medium text-text">Tingkat kesulitan</span>
            <SegmentedControl
              label="Tingkat kesulitan"
              options={DIFFICULTY_OPTIONS}
              value={values.difficulty}
              onChange={(value) => set("difficulty", value)}
              disabled={submitting}
            />
          </div>
          <div className="grid gap-4 md:grid-cols-2">
            <div className="flex flex-col gap-1">
              <span className="text-sm font-medium text-text">Jumlah opsi jawaban</span>
              <NumberStepper
                id={FIELD_ID.option_count ?? "ai-option-count"}
                label="Jumlah opsi jawaban"
                value={values.optionCount}
                onChange={(value) => set("optionCount", value)}
                min={OPTION_COUNT_MIN}
                max={OPTION_COUNT_MAX}
                disabled={submitting}
                describedBy="ai-option-count-hint"
                invalid={Boolean(errors.option_count)}
              />
              <p
                id="ai-option-count-hint"
                className={
                  errors.option_count ? "text-sm text-danger-600" : "text-sm text-text-muted"
                }
              >
                {errors.option_count ?? "3–5 opsi"}
              </p>
            </div>
            <NumberField
              id={FIELD_ID.question_count ?? "ai-question-count"}
              label="Jumlah soal"
              value={values.questionCount}
              onChange={(value) => set("questionCount", value)}
              min={1}
              max={max}
              unit="soal"
              error={errors.question_count}
              hint={
                max < questionLimit
                  ? `Maksimal ${max} soal karena room hampir penuh.`
                  : `1–${questionLimit} soal sekali buat.`
              }
              disabled={submitting}
            />
          </div>
          {figuresAvailable ? (
            <div className="flex flex-col gap-1">
              <label
                htmlFor="ai-include-figures"
                className="flex items-start gap-3 text-sm font-medium text-text"
              >
                <input
                  id="ai-include-figures"
                  type="checkbox"
                  className="mt-0.5 size-5 shrink-0 accent-primary-600"
                  checked={values.includeFigures}
                  disabled={submitting}
                  aria-describedby="ai-include-figures-note"
                  aria-invalid={errors.include_figures ? true : undefined}
                  onChange={(event) => set("includeFigures", event.target.checked)}
                />
                <span>{AI_FIGURES_LABEL}</span>
              </label>
              <p id="ai-include-figures-note" className="pl-8 text-sm text-text-muted">
                {AI_FIGURES_NOTE}
              </p>
              {errors.include_figures ? (
                <p role="alert" className="pl-8 text-sm text-danger-600">
                  {errors.include_figures}
                </p>
              ) : null}
            </div>
          ) : null}
          <p className="text-sm text-text-muted">{AI_DATA_NOTE}</p>
          <DialogFooter>
            <Button
              type="button"
              variant="secondary"
              disabled={submitting}
              onClick={() => onOpenChange(false)}
            >
              Batal
            </Button>
            <Button type="submit" loading={submitting}>
              {AI_SUBMIT_LABEL}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
