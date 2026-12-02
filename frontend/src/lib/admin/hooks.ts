import { useMutation, useQueryClient, type QueryClient } from "@tanstack/react-query";

import {
  api,
  type CreateClassRequest,
  type CreateProctorRequest,
  type CreateStudentRequest,
  type CreateSubjectRequest,
  type CreateTeacherRequest,
  type DeactivateTeacherRequest,
  type ReplaceAssignmentsRequest,
  type ResetPasswordRequest,
  type UpdateClassRequest,
  type UpdateProctorRequest,
  type UpdateSchoolProfileRequest,
  type UpdateStudentRequest,
  type UpdateSubjectRequest,
  type UpdateTeacherRequest,
} from "@/api/client";
import { adminKeys, unwrap, unwrapVoid } from "./queries";

const path = (id: string) => ({ params: { path: { id } } });

function invalidate(qc: QueryClient, ...keys: readonly (readonly string[])[]) {
  for (const key of keys) void qc.invalidateQueries({ queryKey: key });
}

// ---------- Kelas ----------

export function useCreateClass() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (body: CreateClassRequest) =>
      unwrap(await api.POST("/admin/classes", { body })),
    onSuccess: () => invalidate(qc, adminKeys.classesAll, adminKeys.summary, adminKeys.subjectsAll),
  });
}

export function useUpdateClass() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async ({ id, body }: { id: string; body: UpdateClassRequest }) =>
      unwrap(await api.PATCH("/admin/classes/{id}", { ...path(id), body })),
    onSuccess: () =>
      invalidate(qc, adminKeys.classesAll, adminKeys.teachingAll, adminKeys.studentsAll),
  });
}

export function useArchiveClass() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (id: string) =>
      unwrap(await api.POST("/admin/classes/{id}/archive", path(id))),
    onSuccess: () =>
      invalidate(
        qc,
        adminKeys.classesAll,
        adminKeys.summary,
        adminKeys.subjectsAll,
        adminKeys.teachingAll,
      ),
  });
}

export function useRestoreClass() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (id: string) =>
      unwrap(await api.POST("/admin/classes/{id}/restore", path(id))),
    onSuccess: () =>
      invalidate(
        qc,
        adminKeys.classesAll,
        adminKeys.summary,
        adminKeys.subjectsAll,
        adminKeys.teachingAll,
      ),
  });
}

export function useDeleteClass() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (id: string) => unwrapVoid(await api.DELETE("/admin/classes/{id}", path(id))),
    onSuccess: () => invalidate(qc, adminKeys.classesAll, adminKeys.summary, adminKeys.subjectsAll),
  });
}

// ---------- Mata pelajaran ----------

export function useCreateSubject() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (body: CreateSubjectRequest) =>
      unwrap(await api.POST("/admin/subjects", { body })),
    onSuccess: () => invalidate(qc, adminKeys.subjectsAll, adminKeys.summary, adminKeys.classesAll),
  });
}

export function useUpdateSubject() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async ({ id, body }: { id: string; body: UpdateSubjectRequest }) =>
      unwrap(await api.PATCH("/admin/subjects/{id}", { ...path(id), body })),
    onSuccess: () =>
      invalidate(qc, adminKeys.subjectsAll, adminKeys.teachingAll, adminKeys.teachersAll),
  });
}

export function useArchiveSubject() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (id: string) =>
      unwrap(await api.POST("/admin/subjects/{id}/archive", path(id))),
    onSuccess: () =>
      invalidate(
        qc,
        adminKeys.subjectsAll,
        adminKeys.summary,
        adminKeys.classesAll,
        adminKeys.teachingAll,
      ),
  });
}

export function useRestoreSubject() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (id: string) =>
      unwrap(await api.POST("/admin/subjects/{id}/restore", path(id))),
    onSuccess: () =>
      invalidate(
        qc,
        adminKeys.subjectsAll,
        adminKeys.summary,
        adminKeys.classesAll,
        adminKeys.teachingAll,
      ),
  });
}

export function useDeleteSubject() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (id: string) =>
      unwrapVoid(await api.DELETE("/admin/subjects/{id}", path(id))),
    onSuccess: () => invalidate(qc, adminKeys.subjectsAll, adminKeys.summary, adminKeys.classesAll),
  });
}

// ---------- Guru pengampu ----------

export function useReplaceAssignments() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (body: ReplaceAssignmentsRequest) =>
      unwrap(await api.PUT("/admin/teaching-assignments", { body })),
    onSuccess: (_data, body) =>
      invalidate(
        qc,
        adminKeys.teaching(body.subject_id),
        adminKeys.subjectsAll,
        adminKeys.classesAll,
        adminKeys.teachersAll,
        adminKeys.summary,
      ),
  });
}

// ---------- Guru ----------

export function useCreateTeacher() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (body: CreateTeacherRequest) =>
      unwrap(await api.POST("/admin/teachers", { body })),
    onSuccess: () =>
      invalidate(qc, adminKeys.teachersAll, adminKeys.summary, adminKeys.teachingAll),
  });
}

export function useUpdateTeacher() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async ({ id, body }: { id: string; body: UpdateTeacherRequest }) =>
      unwrap(await api.PATCH("/admin/teachers/{id}", { ...path(id), body })),
    onSuccess: (_d, { id }) =>
      invalidate(qc, adminKeys.teachersAll, adminKeys.teacher(id), adminKeys.teachingAll),
  });
}

export function useActivateTeacher() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (id: string) =>
      unwrap(await api.POST("/admin/teachers/{id}/activate", path(id))),
    onSuccess: (_d, id) =>
      invalidate(
        qc,
        adminKeys.teachersAll,
        adminKeys.teacher(id),
        adminKeys.summary,
        adminKeys.teachingAll,
      ),
  });
}

export function useDeactivateTeacher() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async ({ id, body }: { id: string; body?: DeactivateTeacherRequest }) =>
      unwrap(await api.POST("/admin/teachers/{id}/deactivate", { ...path(id), body: body ?? {} })),
    onSuccess: (_d, { id }) =>
      invalidate(
        qc,
        adminKeys.teachersAll,
        adminKeys.teacher(id),
        adminKeys.summary,
        adminKeys.teachingAll,
      ),
  });
}

export function useResetTeacherPassword() {
  return useMutation({
    mutationFn: async ({ id, body }: { id: string; body: ResetPasswordRequest }) =>
      unwrapVoid(await api.POST("/admin/teachers/{id}/reset-password", { ...path(id), body })),
  });
}

// ---------- Pengawas (S10) ----------

export function useCreateProctor() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (body: CreateProctorRequest) =>
      unwrap(await api.POST("/admin/proctors", { body })),
    onSuccess: () => invalidate(qc, adminKeys.proctorsAll, adminKeys.summary),
  });
}

export function useUpdateProctor() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async ({ id, body }: { id: string; body: UpdateProctorRequest }) =>
      unwrap(await api.PATCH("/admin/proctors/{id}", { ...path(id), body })),
    onSuccess: () => invalidate(qc, adminKeys.proctorsAll),
  });
}

export function useActivateProctor() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (id: string) =>
      unwrap(await api.POST("/admin/proctors/{id}/activate", path(id))),
    onSuccess: () => invalidate(qc, adminKeys.proctorsAll, adminKeys.summary),
  });
}

export function useDeactivateProctor() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (id: string) =>
      unwrap(await api.POST("/admin/proctors/{id}/deactivate", path(id))),
    onSuccess: () => invalidate(qc, adminKeys.proctorsAll, adminKeys.summary),
  });
}

export function useResetProctorPassword() {
  return useMutation({
    mutationFn: async ({ id, body }: { id: string; body: ResetPasswordRequest }) =>
      unwrapVoid(await api.POST("/admin/proctors/{id}/reset-password", { ...path(id), body })),
  });
}

// ---------- Siswa ----------

export function useCreateStudent() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (body: CreateStudentRequest) =>
      unwrap(await api.POST("/admin/students", { body })),
    onSuccess: () => invalidate(qc, adminKeys.studentsAll, adminKeys.summary, adminKeys.classesAll),
  });
}

export function useUpdateStudent() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async ({ id, body }: { id: string; body: UpdateStudentRequest }) =>
      unwrap(await api.PATCH("/admin/students/{id}", { ...path(id), body })),
    onSuccess: () => invalidate(qc, adminKeys.studentsAll, adminKeys.classesAll),
  });
}

export function useActivateStudent() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (id: string) =>
      unwrap(await api.POST("/admin/students/{id}/activate", path(id))),
    onSuccess: () => invalidate(qc, adminKeys.studentsAll, adminKeys.summary, adminKeys.classesAll),
  });
}

export function useDeactivateStudent() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (id: string) =>
      unwrap(await api.POST("/admin/students/{id}/deactivate", path(id))),
    onSuccess: () => invalidate(qc, adminKeys.studentsAll, adminKeys.summary, adminKeys.classesAll),
  });
}

export function useResetStudentPassword() {
  return useMutation({
    mutationFn: async ({ id, body }: { id: string; body: ResetPasswordRequest }) =>
      unwrapVoid(await api.POST("/admin/students/{id}/reset-password", { ...path(id), body })),
  });
}

// ---------- Profil & tampilan sekolah ----------

const BRANDING_KEY = ["branding"] as const;

function afterProfileChange(qc: QueryClient) {
  invalidate(qc, adminKeys.schoolProfile, BRANDING_KEY, adminKeys.summary);
}

/** openapi-fetch: body multipart dikirim sebagai `FormData` dengan satu field `file`. */
const multipart = (file: File) => ({
  body: { file: file as unknown as string },
  bodySerializer: (b: { file: unknown }) => {
    const fd = new FormData();
    fd.append("file", b.file as File);
    return fd;
  },
});

export function useUpdateSchoolProfile() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (body: UpdateSchoolProfileRequest) =>
      unwrap(await api.PUT("/admin/school-profile", { body })),
    onSuccess: (data) => {
      qc.setQueryData(adminKeys.schoolProfile, data);
      afterProfileChange(qc);
    },
  });
}

export function useUploadLogo() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (file: File) =>
      unwrap(await api.PUT("/admin/school-profile/logo", multipart(file))),
    onSuccess: (data) => {
      qc.setQueryData(adminKeys.schoolProfile, data);
      afterProfileChange(qc);
    },
  });
}

export function useDeleteLogo() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async () => unwrap(await api.DELETE("/admin/school-profile/logo")),
    onSuccess: (data) => {
      qc.setQueryData(adminKeys.schoolProfile, data);
      afterProfileChange(qc);
    },
  });
}

export function useUploadLoginBackground() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (file: File) =>
      unwrap(await api.PUT("/admin/school-profile/login-background", multipart(file))),
    onSuccess: (data) => {
      qc.setQueryData(adminKeys.schoolProfile, data);
      afterProfileChange(qc);
    },
  });
}

export function useDeleteLoginBackground() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async () => unwrap(await api.DELETE("/admin/school-profile/login-background")),
    onSuccess: (data) => {
      qc.setQueryData(adminKeys.schoolProfile, data);
      afterProfileChange(qc);
    },
  });
}
