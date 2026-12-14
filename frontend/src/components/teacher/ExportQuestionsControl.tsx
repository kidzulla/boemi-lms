import { useQuery, useQueryClient } from "@tanstack/react-query";
import { FileDown } from "lucide-react";
import { useMemo, useState } from "react";

import type { RoomItem, SchoolLetterhead, TeacherQuestion } from "@/api/client";
import { Button } from "@/components/ui/button";
import { useToast } from "@/components/ui/toast";
import { useMe } from "@/lib/auth/hooks";
import {
  buildSheetModel,
  countMissingKeys,
  ExportError,
  exportQuestions,
  pdfBlock,
  pdfBlockPlace,
  type ExportFailure,
  type ExportFormat,
  type ExportOptions,
} from "@/lib/teacher/export";
import { letterheadQueryOptions } from "@/lib/teacher/queries";
import {
  EXPORT_BUTTON_LABEL,
  EXPORT_EMPTY_MESSAGE,
  EXPORT_FAILED_MESSAGE,
  EXPORT_IMAGE_FAILED_MESSAGE,
  ExportQuestionsDialog,
} from "./ExportQuestionsDialog";

const FAILURE_MESSAGE: Record<ExportFailure, string | null> = {
  empty: EXPORT_EMPTY_MESSAGE,
  image: EXPORT_IMAGE_FAILED_MESSAGE,
  failed: EXPORT_FAILED_MESSAGE,
  // The refreshed question list makes the dialog show where the text is and
  // switch to Word, so no separate message is needed.
  pdf_unsupported: null,
};

const NO_LETTERHEAD: SchoolLetterhead = { name: "" };

export interface ExportQuestionsControlProps {
  room: RoomItem;
  /** Soal tersimpan room ini, urutan guru. */
  questions: TeacherQuestion[];
  /** Sebelum dialog dibuka (mis. simpan soal yang sedang diubah); `false` membatalkan. */
  beforeOpen?: () => Promise<boolean>;
}

/**
 * Tombol "Ekspor soal" + dialognya (S21). File dibuat di browser guru
 * (ADR-27); pustaka PDF dan Word baru dimuat saat guru menekan Ekspor.
 */
export function ExportQuestionsControl({
  room,
  questions,
  beforeOpen,
}: ExportQuestionsControlProps) {
  const [open, setOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const queryClient = useQueryClient();
  const { toast } = useToast();
  const teacherName = useMe()?.full_name ?? "";
  const letterhead = useQuery({ ...letterheadQueryOptions, enabled: open });

  const pdfBlockedAt = useMemo(() => {
    if (!open || questions.length === 0) return null;
    const block = pdfBlock(
      buildSheetModel({
        room,
        questions,
        letterhead: letterhead.data ?? NO_LETTERHEAD,
        teacherName,
        options: { columns: 1, withKey: false },
      }),
    );
    return block ? pdfBlockPlace(block) : null;
  }, [open, room, questions, letterhead.data, teacherName]);

  const run = async (format: ExportFormat, options: ExportOptions) => {
    setBusy(true);
    setError(null);
    try {
      const { fileName } = await exportQuestions({
        queryClient,
        room,
        teacherName,
        format,
        options,
      });
      setOpen(false);
      toast({ title: "Soal diekspor", description: fileName, variant: "success" });
    } catch (err) {
      setError(err instanceof ExportError ? FAILURE_MESSAGE[err.reason] : EXPORT_FAILED_MESSAGE);
    } finally {
      setBusy(false);
    }
  };

  const empty = questions.length === 0;
  return (
    <>
      <Button
        type="button"
        variant="secondary"
        disabled={empty}
        title={empty ? EXPORT_EMPTY_MESSAGE : undefined}
        onClick={async () => {
          if (beforeOpen && !(await beforeOpen())) return;
          setError(null);
          setOpen(true);
        }}
      >
        <FileDown aria-hidden="true" />
        {EXPORT_BUTTON_LABEL}
      </Button>
      {open ? (
        <ExportQuestionsDialog
          open
          onOpenChange={setOpen}
          pdfBlockedAt={pdfBlockedAt}
          missingKeyCount={countMissingKeys(questions)}
          busy={busy}
          error={error}
          onExport={(format, options) => void run(format, options)}
        />
      ) : null}
    </>
  );
}
