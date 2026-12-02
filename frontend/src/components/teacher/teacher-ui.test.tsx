import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import type { ImageUploadResponse, RoomItem } from "@/api/client";
import type * as ImageUploaderModule from "@/components/ui/image-uploader";
import { exportFileName } from "@/lib/teacher";
import { renderWithRouter } from "@/test/render";
import { ImageUploadSheet } from "./ImageUploadSheet";
import { CloseRoomDialog, ActivateRoomDialog } from "./RoomDialogs";
import { progressSummary, roomDestination } from "./RoomList";
import { RoomShareCard } from "./RoomShareCard";
import { activeTeacherNav, teacherSubtitle } from "./TeacherShell";

// Kompresi browser (web worker + canvas) tidak tersedia di jsdom: lewati saja.
vi.mock("@/components/ui/image-uploader", async (importActual) => ({
  ...(await importActual<typeof ImageUploaderModule>()),
  compressForUpload: async (file: File) => file,
}));

const uploaded: ImageUploadResponse = {
  image_key: "questions/x",
  url: "/img/x",
  thumb_url: "/img/x-thumb",
  width: 800,
  height: 600,
  bytes: 1000,
  expires_at: "2026-11-18T09:00:00Z",
};

describe("TeacherShell helpers", () => {
  it("keeps Daftar Room active on every room page except Buat Room", () => {
    expect(activeTeacherNav("/guru/room")).toBe("list");
    expect(activeTeacherNav("/guru/room/abc/soal")).toBe("list");
    expect(activeTeacherNav("/guru/room/baru")).toBe("new");
    expect(activeTeacherNav("/guru/pengawas")).toBe("monitor");
    expect(activeTeacherNav("/siswa")).toBeNull();
  });

  it("lists the taught subjects under the teacher name", () => {
    expect(teacherSubtitle(["IPA", "Informatika"])).toBe("Guru IPA · Informatika");
    expect(teacherSubtitle(undefined)).toBe("Guru");
  });
});

describe("RoomList helpers", () => {
  const progress = { started: 30, submitted: 27, expected: 32, participants: 32 };

  it("opens drafts in the editor and other rooms on the room page", () => {
    expect(roomDestination({ status: "draft" })).toEqual({
      to: "/guru/room/$id/soal",
      action: "Lanjutkan",
    });
    expect(roomDestination({ status: "active" }).action).toBe("Pantau");
    expect(roomDestination({ status: "closed" }).action).toBe("Rekap");
  });

  it("summarises progress", () => {
    expect(progressSummary({ status: "active", progress, question_count: 10 })).toEqual({
      label: "27 dari 32 sudah mengirim",
      percent: 84,
    });
    expect(progressSummary({ status: "draft", progress, question_count: 12 }).label).toBe(
      "12 soal · belum aktif",
    );
  });
});

describe("ImageUploadSheet", () => {
  it("rejects HEIC with the design message, then uploads and uses a JPG", async () => {
    const user = userEvent.setup({ applyAccept: false });
    const upload = vi.fn().mockResolvedValue(uploaded);
    const onUse = vi.fn();
    const onOpenChange = vi.fn();
    render(
      <ImageUploadSheet
        open
        onOpenChange={onOpenChange}
        target={{ kind: "option", letter: "C" }}
        upload={upload}
        onUse={onUse}
      />,
    );
    expect(screen.getByRole("dialog", { name: "Gambar untuk opsi C" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Pakai gambar" })).toBeDisabled();
    expect(screen.getByText("Pilih gambar dulu")).toBeInTheDocument();

    const input = document.querySelector<HTMLInputElement>('input[type="file"]')!;
    await user.upload(input, new File(["x"], "usus-besar.heic", { type: "image/heic" }));
    expect(screen.getByRole("alert")).toHaveTextContent(
      "usus-besar.heic. Format HEIC belum didukung. Pakai JPG, PNG, atau WebP.",
    );
    expect(upload).not.toHaveBeenCalled();

    await user.upload(input, new File(["abc"], "usus-besar.jpg", { type: "image/jpeg" }));
    await waitFor(() => expect(screen.getByText("Terunggah")).toBeInTheDocument());
    expect(upload).toHaveBeenCalledOnce();
    await user.click(screen.getByRole("button", { name: "Pakai gambar" }));
    expect(onUse).toHaveBeenCalledWith(uploaded, expect.stringContaining("KB"));
    expect(onOpenChange).toHaveBeenCalledWith(false);
  });
});

describe("Room dialogs", () => {
  const room: Pick<
    RoomItem,
    "code" | "duration_minutes" | "shuffle_questions" | "shuffle_options" | "target_classes"
  > = {
    code: "K7M4QX",
    duration_minutes: 40,
    shuffle_questions: true,
    shuffle_options: true,
    target_classes: [{ id: "c", name: "8B", academic_year: "2026/2027" }],
  };

  it("summarises the room before activation and shows the busy label", () => {
    const { rerender } = render(
      <ActivateRoomDialog
        open
        onOpenChange={() => undefined}
        room={room}
        questionCount={10}
        allKeyed
        onConfirm={() => undefined}
      />,
    );
    const dialog = screen.getByRole("dialog", { name: "Aktifkan room?" });
    expect(dialog).toHaveTextContent("10, semua punya kunci");
    expect(dialog).toHaveTextContent("40 menit per siswa");
    expect(dialog).toHaveTextContent("Soal dan opsi diacak");
    expect(dialog).toHaveTextContent("K7M4QX");
    rerender(
      <ActivateRoomDialog
        open
        onOpenChange={() => undefined}
        room={room}
        questionCount={10}
        allKeyed
        processing
        onConfirm={() => undefined}
      />,
    );
    expect(screen.getByRole("button", { name: /Mengaktifkan…/ })).toBeDisabled();
  });

  it("warns about running students when closing", () => {
    render(
      <CloseRoomDialog
        open
        onOpenChange={() => undefined}
        running={4}
        notStarted={1}
        onConfirm={() => undefined}
      />,
    );
    const dialog = screen.getByRole("alertdialog", { name: "Tutup room?" });
    expect(dialog).toHaveTextContent("4 siswa masih mengerjakan.");
    expect(dialog).toHaveTextContent("1 siswa yang belum mulai tercatat Tidak mengerjakan.");
  });
});

describe("RoomShareCard", () => {
  it("copies the Room ID and the full link", async () => {
    const user = userEvent.setup();
    const writeText = vi.spyOn(navigator.clipboard, "writeText").mockResolvedValue();
    renderWithRouter(
      <RoomShareCard
        room={{ code: "K7M4QX", link: "/r/K7M4QX", target_classes: [] }}
        origin="https://ujian.sekolah.sch.id"
      />,
    );
    expect(await screen.findByText("ujian.sekolah.sch.id/r/K7M4QX")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Salin Room ID" }));
    expect(writeText).toHaveBeenCalledWith("K7M4QX");
    expect(await screen.findByText("Room ID tersalin")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Salin link room" }));
    expect(writeText).toHaveBeenCalledWith("https://ujian.sekolah.sch.id/r/K7M4QX");
  });
});

describe("exportFileName", () => {
  it("reads the file name from Content-Disposition", () => {
    expect(
      exportFileName('attachment; filename="nilai-SVWCKV-ulangan-20261117.xlsx"', "x.xlsx"),
    ).toBe("nilai-SVWCKV-ulangan-20261117.xlsx");
    expect(exportFileName(null, "rekap-nilai.xlsx")).toBe("rekap-nilai.xlsx");
  });
});
