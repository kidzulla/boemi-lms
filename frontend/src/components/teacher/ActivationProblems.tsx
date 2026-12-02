import { Plus } from "lucide-react";

import type { RoomProblem } from "@/api/client";
import { Banner } from "@/components/ui/banner";
import { Button } from "@/components/ui/button";

export interface ActivationProblemsProps {
  problems: RoomProblem[];
  /** Buka soal bermasalah di editor (navigasi ke `/guru/room/:id/soal?soal=`). */
  onOpenQuestion?: (problem: RoomProblem) => void;
  /** Buka editor untuk menambah soal (room kosong). */
  onAddQuestion?: () => void;
  onDismiss?: () => void;
}

export const NOT_READY_TITLE = "Room belum bisa diaktifkan";

/**
 * Daftar soal yang belum lengkap dari `409 ROOM_NOT_READY` (FR-06): tiap
 * item membuka soal yang dimaksud supaya guru bisa langsung melengkapinya.
 */
export function ActivationProblems({
  problems,
  onOpenQuestion,
  onAddQuestion,
  onDismiss,
}: ActivationProblemsProps) {
  if (problems.length === 0) return null;
  const empty = problems.some((p) => p.problem === "no_questions");
  return (
    <Banner
      variant="warning"
      title={NOT_READY_TITLE}
      action={
        onDismiss ? (
          <Button type="button" variant="ghost" size="sm" onClick={onDismiss}>
            Tutup
          </Button>
        ) : undefined
      }
    >
      {empty ? (
        <div className="flex flex-col items-start gap-2">
          <p>Belum ada soal. Tambahkan minimal satu soal dengan kunci jawaban.</p>
          {onAddQuestion ? (
            <Button type="button" variant="secondary" size="sm" onClick={onAddQuestion}>
              <Plus aria-hidden="true" />
              Tambah soal
            </Button>
          ) : null}
        </div>
      ) : (
        <ul className="flex flex-col gap-1" aria-label="Soal yang belum lengkap">
          {problems.map((p) => (
            <li key={p.question_id ?? p.problem}>
              {onOpenQuestion && p.question_id ? (
                <button
                  type="button"
                  onClick={() => onOpenQuestion(p)}
                  className="rounded-sm text-left underline-offset-2 hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary-600"
                >
                  {p.message}
                </button>
              ) : (
                p.message
              )}
            </li>
          ))}
        </ul>
      )}
    </Banner>
  );
}
