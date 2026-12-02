import { ApiError } from "@/api/client";

/** Peta `ApiError.fields` ke `{ [field]: pesan }` untuk form; kosong bila bukan VALIDATION_ERROR. */
export function fieldErrors(error: unknown): Record<string, string> {
  if (!(error instanceof ApiError) || !error.fields) return {};
  const out: Record<string, string> = {};
  for (const f of error.fields) if (!(f.field in out)) out[f.field] = f.message;
  return out;
}

/** Field pertama yang bermasalah menurut urutan `order` (untuk memindahkan fokus). */
export function firstErrorField(
  errors: Record<string, string>,
  order: readonly string[],
): string | null {
  for (const key of order) if (errors[key]) return key;
  const any = Object.keys(errors)[0];
  return any ?? null;
}

/** Kode error, atau `null` bila bukan `ApiError`. */
export function errorCode(error: unknown): string | null {
  return error instanceof ApiError ? error.code : null;
}
