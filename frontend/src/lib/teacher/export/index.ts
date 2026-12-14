import type { QueryClient } from "@tanstack/react-query";

import type { RoomItem } from "@/api/client";

import { letterheadQueryOptions, questionsQueryOptions } from "../queries";
import { ImageLoadError, prepareImages } from "./images";
import {
  buildSheetModel,
  pdfBlock,
  sheetFileName,
  sheetImageUrls,
  type ExportFormat,
  type ExportOptions,
} from "./model";

export * from "./model";
export { ImageLoadError } from "./images";

/**
 * Exports a room's saved questions as a print-ready file, built in the
 * teacher's browser (S21, ADR-27; docs/TRD.md 6.17).
 */

/** Why an export stopped; the dialog maps each to its microcopy. */
export type ExportFailure = "empty" | "image" | "pdf_unsupported" | "failed";

export class ExportError extends Error {
  readonly reason: ExportFailure;

  constructor(reason: ExportFailure, cause?: unknown) {
    super(reason, { cause });
    this.name = "ExportError";
    this.reason = reason;
  }
}

export function saveBlob(blob: Blob, fileName: string): void {
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = fileName;
  document.body.appendChild(a);
  a.click();
  a.remove();
  window.setTimeout(() => URL.revokeObjectURL(url), 1000);
}

export interface ExportRequest {
  queryClient: QueryClient;
  room: Pick<RoomItem, "id" | "code" | "title" | "subject" | "duration_minutes">;
  teacherName: string;
  format: ExportFormat;
  options: ExportOptions;
}

export async function exportQuestions({
  queryClient,
  room,
  teacherName,
  format,
  options,
}: ExportRequest): Promise<{ fileName: string }> {
  try {
    // Fresh list: signed image URLs live 15 minutes, and the file must match
    // what is saved right now.
    const [list, letterhead] = await Promise.all([
      queryClient.fetchQuery({ ...questionsQueryOptions(room.id), staleTime: 0 }),
      queryClient.fetchQuery(letterheadQueryOptions),
    ]);
    if (list.items.length === 0) throw new ExportError("empty");

    const model = buildSheetModel({
      room,
      questions: list.items,
      letterhead,
      teacherName,
      options,
    });
    if (format === "pdf" && pdfBlock(model)) throw new ExportError("pdf_unsupported");

    const images = await prepareImages(sheetImageUrls(model));
    const blob =
      format === "pdf"
        ? await (await import("./pdf-render")).renderPdf(model, images)
        : await (await import("./docx")).renderDocx(model, images);

    const fileName = sheetFileName(room, format);
    saveBlob(blob, fileName);
    return { fileName };
  } catch (error) {
    if (error instanceof ExportError) throw error;
    if (error instanceof ImageLoadError) throw new ExportError("image", error);
    throw new ExportError("failed", error);
  }
}
