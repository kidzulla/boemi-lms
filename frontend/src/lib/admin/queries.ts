import { queryOptions } from "@tanstack/react-query";

import type { operations } from "@/api/schema";
import { ApiError, api, type ApiErrorBody } from "@/api/client";

interface Result<T> {
  data?: T;
  error?: ApiErrorBody;
  response: Response;
}

/** Lempar `ApiError` bila gagal; kembalikan `data` bila sukses. */
export async function unwrap<T>(result: Result<T>): Promise<T> {
  if (result.error || result.data === undefined) {
    throw new ApiError(result.response.status, result.error);
  }
  return result.data;
}

/** Untuk respons 204 tanpa isi. */
export async function unwrapVoid(result: Result<unknown>): Promise<void> {
  if (result.error) throw new ApiError(result.response.status, result.error);
}

export type ListParams = NonNullable<operations["admin_classes_list"]["parameters"]["query"]>;
export type AccountListParams = NonNullable<
  operations["admin_teachers_list"]["parameters"]["query"]
>;
export type StudentListParams = NonNullable<
  operations["admin_students_list"]["parameters"]["query"]
>;

export const adminKeys = {
  all: ["admin"] as const,
  summary: ["admin", "summary"] as const,
  system: ["admin", "system"] as const,
  classes: (params: ListParams) => ["admin", "classes", params] as const,
  classesAll: ["admin", "classes"] as const,
  subjects: (params: ListParams) => ["admin", "subjects", params] as const,
  subjectsAll: ["admin", "subjects"] as const,
  teaching: (subjectId: string) => ["admin", "teaching", subjectId] as const,
  teachingAll: ["admin", "teaching"] as const,
  teachers: (params: AccountListParams) => ["admin", "teachers", params] as const,
  teachersAll: ["admin", "teachers"] as const,
  teacher: (id: string) => ["admin", "teacher", id] as const,
  proctors: (params: AccountListParams) => ["admin", "proctors", params] as const,
  proctorsAll: ["admin", "proctors"] as const,
  students: (params: StudentListParams) => ["admin", "students", params] as const,
  studentsAll: ["admin", "students"] as const,
  schoolProfile: ["admin", "school-profile"] as const,
};

export const summaryQueryOptions = queryOptions({
  queryKey: adminKeys.summary,
  queryFn: async () => unwrap(await api.GET("/admin/summary")),
  staleTime: 30_000,
});

/** /admin/sistem (ADR-09); disk & backup jarang berubah, cek ulang tiap menit. */
export const systemQueryOptions = queryOptions({
  queryKey: adminKeys.system,
  queryFn: async () => unwrap(await api.GET("/admin/system")),
  staleTime: 60_000,
});

export const classesQueryOptions = (params: ListParams) =>
  queryOptions({
    queryKey: adminKeys.classes(params),
    queryFn: async () => unwrap(await api.GET("/admin/classes", { params: { query: params } })),
  });

export const subjectsQueryOptions = (params: ListParams) =>
  queryOptions({
    queryKey: adminKeys.subjects(params),
    queryFn: async () => unwrap(await api.GET("/admin/subjects", { params: { query: params } })),
  });

export const teachingQueryOptions = (subjectId: string) =>
  queryOptions({
    queryKey: adminKeys.teaching(subjectId),
    queryFn: async () =>
      unwrap(
        await api.GET("/admin/teaching-assignments", {
          params: { query: { subject_id: subjectId } },
        }),
      ),
  });

export const teachersQueryOptions = (params: AccountListParams) =>
  queryOptions({
    queryKey: adminKeys.teachers(params),
    queryFn: async () => unwrap(await api.GET("/admin/teachers", { params: { query: params } })),
  });

/** /admin/pengawas (S10, FR-54). */
export const proctorsQueryOptions = (params: AccountListParams) =>
  queryOptions({
    queryKey: adminKeys.proctors(params),
    queryFn: async () => unwrap(await api.GET("/admin/proctors", { params: { query: params } })),
  });

export const teacherQueryOptions = (id: string) =>
  queryOptions({
    queryKey: adminKeys.teacher(id),
    queryFn: async () =>
      unwrap(await api.GET("/admin/teachers/{id}", { params: { path: { id } } })),
    staleTime: 0,
  });

export const studentsQueryOptions = (params: StudentListParams) =>
  queryOptions({
    queryKey: adminKeys.students(params),
    queryFn: async () => unwrap(await api.GET("/admin/students", { params: { query: params } })),
  });

export const schoolProfileQueryOptions = queryOptions({
  queryKey: adminKeys.schoolProfile,
  queryFn: async () => unwrap(await api.GET("/admin/school-profile")),
});
