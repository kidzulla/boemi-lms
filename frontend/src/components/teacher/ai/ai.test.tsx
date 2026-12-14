import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import {
  AI_DAILY_LIMIT,
  AI_SAVE_NEED_ONE,
  acceptAll,
  aiButtonHint,
  aiButtonState,
  failureMessage,
  failureRetryable,
  formValuesFromParams,
  initialFormValues,
  maxQuestionCount,
  requestSummary,
  reviewSummary,
  toGenerateParams,
  toReviewItems,
  validateDraft,
  validateForm,
  withoutImage,
} from "@/lib/teacher";

import { AiGenerateButton } from "./AiGenerateButton";
import { AiGenerateForm } from "./AiGenerateForm";
import { AiDraftsReadyCard, AiGenerationStatusCard } from "./AiGenerationStatusCard";
import { RelevanceDialog } from "./RelevanceDialog";
import { ReviewDraftCard } from "./ReviewDraftCard";
import { ReviewSaveBar } from "./ReviewSaveBar";
import {
  FIGURE_URL,
  SUBJECTS,
  aiStatus,
  drafts,
  emptyFormValues,
  figureDraft,
  formValues,
  params,
} from "./fixtures";

const first = drafts[0]!;

describe("aturan Buat soal dengan AI", () => {
  it("menentukan keadaan tombol dari status server", () => {
    const base = { editable: true, status: aiStatus, waiting: false, reviewable: false };
    expect(aiButtonState(base)).toBe("on");
    expect(aiButtonState({ ...base, editable: false })).toBe("hidden");
    expect(aiButtonState({ ...base, status: undefined })).toBe("hidden");
    expect(aiButtonState({ ...base, waiting: true })).toBe("pending");
    expect(aiButtonState({ ...base, reviewable: true })).toBe("review");
    expect(aiButtonState({ ...base, status: { ...aiStatus, remaining_today: 0 } })).toBe("quota");
    expect(aiButtonState({ ...base, status: { ...aiStatus, room_capacity_left: 0 } })).toBe("full");
    const off = { ...aiStatus, available: false };
    expect(aiButtonState({ ...base, status: { ...off, unavailable_reason: "disabled" } })).toBe(
      "hidden",
    );
    expect(aiButtonState({ ...base, status: { ...off, unavailable_reason: "problem" } })).toBe(
      "hidden",
    );
    expect(
      aiButtonState({ ...base, status: { ...off, unavailable_reason: "monthly_limit" } }),
    ).toBe("monthly");
  });

  it("menulis sisa jatah dan alasan nonaktif, batas soal dari server", () => {
    expect(aiButtonHint("on", aiStatus, 100)).toBe("Sisa 3 dari 5 hari ini");
    expect(aiButtonHint("full", aiStatus, 40)).toBe("Room ini sudah berisi 40 soal.");
    expect(aiButtonHint("quota", aiStatus, 100)).toContain(AI_DAILY_LIMIT);
    expect(aiButtonHint("quota", aiStatus, 100)).toMatch(/Jatah pulih pukul \d{2}\.\d{2}\./);
  });

  it("memvalidasi form seperti server dan membatasi jumlah soal dengan kapasitas", () => {
    expect(validateForm(formValues, SUBJECTS, 88, 30)).toEqual({});
    const errors = validateForm(
      { ...emptyFormValues, topic: "abc", optionCount: 2, questionCount: 31 },
      SUBJECTS,
      88,
      30,
    );
    expect(errors).toEqual({
      grade: "Pilih kelas.",
      subject: "Pilih mata pelajaran.",
      topic: "Isi bab atau subbab minimal 5 karakter.",
      option_count: "Isi antara 3 dan 5",
      question_count: "Isi antara 1 dan 30",
    });
    expect(validateForm({ ...formValues, questionCount: 6 }, SUBJECTS, 5, 30).question_count).toBe(
      "Isi antara 1 dan 5",
    );
    expect(validateForm({ ...formValues, topic: "a".repeat(501) }, SUBJECTS, 88, 30).topic).toBe(
      "Bab atau subbab maksimal 500 karakter.",
    );
    expect(maxQuestionCount(5, 30)).toBe(5);
    expect(maxQuestionCount(300, 30)).toBe(30);
    expect(initialFormValues({ ...aiStatus, room_capacity_left: 4 }).questionCount).toBe(4);
  });

  it("jumlah soal mengikuti batas yang diatur sekolah, naik maupun turun", () => {
    expect(maxQuestionCount(88, 50)).toBe(50);
    expect(maxQuestionCount(88, 10)).toBe(10);
    expect(maxQuestionCount(40, 50)).toBe(40);
    expect(validateForm({ ...formValues, questionCount: 50 }, SUBJECTS, 88, 50)).toEqual({});
    expect(
      validateForm({ ...formValues, questionCount: 51 }, SUBJECTS, 88, 50).question_count,
    ).toBe("Isi antara 1 dan 50");
    expect(
      validateForm({ ...formValues, questionCount: 11 }, SUBJECTS, 88, 10).question_count,
    ).toBe("Isi antara 1 dan 10");
    expect(initialFormValues({ ...aiStatus, max_questions_per_request: 6 }).questionCount).toBe(6);
  });

  it("menyusun body permintaan dan ringkasannya", () => {
    expect(toGenerateParams({ ...formValues, topic: "  Bab 3\n SPLDV " })).toMatchObject({
      level: "smp",
      grade: 8,
      topic: "Bab 3 SPLDV",
      option_count: 4,
      question_count: 10,
    });
    expect(requestSummary(params)).toBe("Matematika · Kelas 8 · Sedang · 3 soal · 4 opsi");
  });

  it("gambar soal mati sebagai bawaan dan ikut body hanya bila dicentang", () => {
    expect(initialFormValues(aiStatus).includeFigures).toBe(false);
    expect(toGenerateParams(formValues).include_figures).toBe(false);
    expect(toGenerateParams({ ...formValues, includeFigures: true }).include_figures).toBe(true);
    // Ubah topik dan Coba lagi membuka form dengan pilihan yang sama.
    expect(formValuesFromParams({ ...params, include_figures: true }).includeFigures).toBe(true);
    expect(formValuesFromParams(params).includeFigures).toBe(false);
  });

  it("Hapus gambar hanya membuang gambar, bukan soalnya", () => {
    const bare = withoutImage(figureDraft);
    expect(bare).toEqual({ body: figureDraft.body, options: figureDraft.options });
    expect(validateDraft(bare)).toEqual({});
  });

  it("membedakan pesan waktu habis, format salah, dan gagal umum", () => {
    expect(failureMessage("timeout")).toContain("Kurangi jumlah soal");
    expect(failureMessage("output_truncated")).toContain("terlalu banyak untuk sekali buat");
    expect(failureMessage("invalid_output")).not.toContain("mengganti model");
    expect(failureRetryable("output_truncated")).toBe(true);
    expect(failureMessage("invalid_output")).toContain("belum sesuai format");
    expect(failureMessage("provider_error")).toContain("Soal belum berhasil dibuat");
    expect(failureMessage("interrupted")).toBe(failureMessage(null));
  });

  it("galat pengaturan mengarahkan ke admin tanpa menawarkan coba lagi", () => {
    const message = failureMessage("config_error");
    expect(message).toContain("Hubungi admin sekolah");
    expect(message).not.toContain("Coba lagi");
    expect(failureRetryable("config_error")).toBe(false);
    expect(failureRetryable("provider_error")).toBe(true);
    expect(failureRetryable(null)).toBe(true);
  });

  it("Terima semua hanya mengenai draf yang belum diputuskan", () => {
    const items = toReviewItems(drafts);
    items[1] = { ...items[1]!, decision: "discarded" };
    items[2] = { ...items[2]!, decision: "modified" };
    const next = acceptAll(items);
    expect(next.map((item) => item.decision)).toEqual(["accepted", "discarded", "modified"]);
    expect(reviewSummary(next)).toBe("2 diterima · 0 belum diputuskan · 1 dibuang");
  });

  it("memvalidasi draf yang diubah seperti soal manual", () => {
    expect(validateDraft(first)).toEqual({});
    const broken = {
      body: " ",
      options: [
        { body: "a", is_correct: false },
        { body: "", is_correct: false },
      ],
    };
    expect(validateDraft(broken)).toEqual({
      body: "Teks soal wajib diisi",
      "options[1].body": "Opsi harus berisi teks",
      options: "Tandai tepat satu kunci jawaban",
    });
  });
});

describe("AiGenerateButton", () => {
  it("aktif dengan sisa jatah, nonaktif dengan alasan yang terbaca, dan bisa tidak tampil", async () => {
    const onClick = vi.fn();
    const { rerender, container } = render(
      <AiGenerateButton state="on" hint="Sisa 3 dari 5 hari ini" onClick={onClick} />,
    );
    const button = screen.getByRole("button", { name: "Buat soal dengan AI" });
    expect(button).toHaveAccessibleDescription("Sisa 3 dari 5 hari ini");
    await userEvent.click(button);
    expect(onClick).toHaveBeenCalledOnce();

    rerender(<AiGenerateButton state="quota" hint={AI_DAILY_LIMIT} onClick={onClick} />);
    expect(screen.getByRole("button", { name: "Buat soal dengan AI" })).toBeDisabled();
    expect(screen.getByText(AI_DAILY_LIMIT)).toBeInTheDocument();

    rerender(<AiGenerateButton state="hidden" hint="" onClick={onClick} />);
    expect(container).toBeEmptyDOMElement();
  });
});

describe("AiGenerateForm", () => {
  const base = {
    open: true,
    onOpenChange: vi.fn(),
    subjects: SUBJECTS,
    remaining: 3,
    dailyLimit: 5,
    capacity: 88,
    questionLimit: 30,
  };

  it("menampilkan jatah dan kapasitas, lalu mengirim isian yang valid", async () => {
    const onSubmit = vi.fn();
    render(<AiGenerateForm {...base} initial={formValues} onSubmit={onSubmit} />);
    expect(screen.getByText(/Sisa 3 dari 5 hari ini/)).toBeInTheDocument();
    expect(screen.getByText(/masih bisa menampung 88 soal/)).toBeInTheDocument();
    expect(screen.getByRole("radio", { name: "Sedang" })).toBeChecked();
    await userEvent.click(screen.getByRole("radio", { name: "Sulit" }));
    await userEvent.click(screen.getByRole("button", { name: "Buat soal" }));
    expect(onSubmit).toHaveBeenCalledWith({ ...formValues, difficulty: "hard" });
  });

  it("pilihan gambar hanya tampil bila sekolah mengizinkan, belum dicentang, dengan catatannya", async () => {
    const onSubmit = vi.fn();
    const { unmount } = render(
      <AiGenerateForm {...base} initial={formValues} onSubmit={onSubmit} />,
    );
    expect(screen.queryByRole("checkbox", { name: "Sertakan gambar bila perlu" })).toBeNull();
    unmount();

    render(<AiGenerateForm {...base} figuresAvailable initial={formValues} onSubmit={onSubmit} />);
    const option = screen.getByRole("checkbox", { name: "Sertakan gambar bila perlu" });
    expect(option).not.toBeChecked();
    expect(option).toHaveAccessibleDescription(
      "Gambar hanya dibuat untuk soal yang memang membutuhkannya, dan hanya pada soal, bukan pada pilihan jawaban.",
    );
    await userEvent.click(screen.getByRole("button", { name: "Buat soal" }));
    expect(onSubmit).toHaveBeenLastCalledWith({ ...formValues, includeFigures: false });
    await userEvent.click(option);
    await userEvent.click(screen.getByRole("button", { name: "Buat soal" }));
    expect(onSubmit).toHaveBeenLastCalledWith({ ...formValues, includeFigures: true });
  });

  it("isian lama yang meminta gambar tidak dikirim setelah sekolah mematikannya", async () => {
    const onSubmit = vi.fn();
    render(
      <AiGenerateForm
        {...base}
        initial={{ ...formValues, includeFigures: true }}
        onSubmit={onSubmit}
      />,
    );
    await userEvent.click(screen.getByRole("button", { name: "Buat soal" }));
    expect(onSubmit).toHaveBeenCalledWith({ ...formValues, includeFigures: false });
  });

  it("menampilkan batas sekolah di keterangan Jumlah soal", () => {
    const { rerender } = render(
      <AiGenerateForm {...base} initial={formValues} onSubmit={vi.fn()} />,
    );
    expect(screen.getByText("1–30 soal sekali buat.")).toBeInTheDocument();
    rerender(
      <AiGenerateForm {...base} questionLimit={50} initial={formValues} onSubmit={vi.fn()} />,
    );
    expect(screen.getByText("1–50 soal sekali buat.")).toBeInTheDocument();
    expect(screen.getByLabelText("Jumlah soal")).toHaveAttribute("max", "50");
  });

  it("menolak isian kosong dengan pesan per field tanpa mengirim", async () => {
    const onSubmit = vi.fn();
    render(<AiGenerateForm {...base} initial={emptyFormValues} onSubmit={onSubmit} />);
    await userEvent.click(screen.getByRole("button", { name: "Buat soal" }));
    expect(onSubmit).not.toHaveBeenCalled();
    expect(screen.getByText("Pilih kelas.")).toBeInTheDocument();
    expect(screen.getByText("Pilih mata pelajaran.")).toBeInTheDocument();
    expect(screen.getByText("Isi bab atau subbab minimal 5 karakter.")).toBeInTheDocument();
  });

  it("room hampir penuh membatasi jumlah soal, dan saran topik mengisi Bab", async () => {
    render(
      <AiGenerateForm
        {...base}
        capacity={5}
        initial={{ ...formValues, questionCount: 5 }}
        notice={{
          variant: "danger",
          text: "Topik ini tidak sesuai dengan Matematika kelas 8.",
          suggestions: ["SPLDV metode eliminasi"],
        }}
        onSubmit={vi.fn()}
      />,
    );
    expect(screen.getByText("Maksimal 5 soal karena room hampir penuh.")).toBeInTheDocument();
    expect(screen.getByRole("alert")).toHaveTextContent("tidak sesuai dengan Matematika kelas 8");
    await userEvent.click(
      screen.getByRole("button", { name: "Pakai saran: SPLDV metode eliminasi" }),
    );
    expect(screen.getByLabelText("Bab atau subbab")).toHaveValue("SPLDV metode eliminasi");
  });
});

describe("kartu status", () => {
  it("menunggu: tahap aktif, alasan editor terkunci, dan Batalkan", async () => {
    const onCancel = vi.fn();
    const { rerender } = render(
      <AiGenerationStatusCard
        phase="relevance_check"
        summary={requestSummary(params)}
        topic={params.topic}
        onCancel={onCancel}
      />,
    );
    const card = screen.getByRole("status");
    expect(within(card).getByText("Memeriksa topik").closest("li")).toHaveAttribute(
      "aria-current",
      "step",
    );
    expect(card).toHaveTextContent("Editor soal dikunci sampai soal selesai dibuat");
    await userEvent.click(screen.getByRole("button", { name: "Batalkan" }));
    expect(onCancel).toHaveBeenCalledOnce();

    rerender(
      <AiGenerationStatusCard
        phase="generating"
        summary={requestSummary(params)}
        topic={params.topic}
        resumed
        cancelling
        onCancel={onCancel}
      />,
    );
    expect(screen.getByText("Membuat soal").closest("li")).toHaveAttribute("aria-current", "step");
    expect(screen.getByText(/kamu mulai sebelumnya masih berjalan/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Membatalkan…" })).toBeDisabled();
  });

  it("draf siap: tidak pindah layar sendiri, guru memilih Tinjau atau Buang", async () => {
    const onReview = vi.fn();
    const onDiscard = vi.fn();
    render(
      <AiDraftsReadyCard
        count={3}
        summary={requestSummary(params)}
        expiresText="29 Nov, 23.01"
        onReview={onReview}
        onDiscard={onDiscard}
      />,
    );
    expect(screen.getByRole("status")).toHaveTextContent("3 draf soal siap ditinjau");
    expect(screen.getByRole("status")).toHaveTextContent("bisa ditinjau sampai 29 Nov, 23.01");
    await userEvent.click(screen.getByRole("button", { name: "Tinjau draf" }));
    await userEvent.click(screen.getByRole("button", { name: "Buang draf" }));
    expect(onReview).toHaveBeenCalledOnce();
    expect(onDiscard).toHaveBeenCalledOnce();
  });
});

describe("RelevanceDialog", () => {
  it("wajib dijawab: tanpa tombol tutup, Escape berarti Ubah topik", async () => {
    const onContinue = vi.fn();
    const onEditTopic = vi.fn();
    render(
      <RelevanceDialog
        open
        subject="Matematika"
        grade={8}
        reason="Metode grafik biasanya dibahas di kelas 9."
        topic={params.topic}
        suggestions={["SPLDV metode substitusi"]}
        onContinue={onContinue}
        onEditTopic={onEditTopic}
        onPickSuggestion={() => undefined}
      />,
    );
    const dialog = screen.getByRole("alertdialog", { name: "Periksa topik dulu" });
    expect(dialog).toHaveTextContent(
      "Topik ini hanya sebagian sesuai dengan Matematika kelas 8. Metode grafik biasanya dibahas di kelas 9.",
    );
    expect(dialog).toHaveTextContent("Jatah hari ini belum berkurang.");
    expect(within(dialog).queryByRole("button", { name: "Tutup" })).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Tetap buat soal" }));
    expect(onContinue).toHaveBeenCalledOnce();
    await userEvent.keyboard("{Escape}");
    expect(onEditTopic).toHaveBeenCalledOnce();
  });

  it("saran topik bisa dipilih, dan nonaktif selama pilihan lain diproses", async () => {
    const onPickSuggestion = vi.fn();
    const props = {
      open: true,
      subject: "Matematika",
      grade: 8,
      reason: "Metode grafik biasanya dibahas di kelas 9.",
      topic: params.topic,
      suggestions: ["SPLDV metode substitusi", "SPLDV metode eliminasi"],
      onContinue: () => undefined,
      onEditTopic: () => undefined,
      onPickSuggestion,
    };
    const view = render(<RelevanceDialog {...props} />);
    await userEvent.click(
      screen.getByRole("button", { name: "Pakai saran: SPLDV metode eliminasi" }),
    );
    expect(onPickSuggestion).toHaveBeenCalledExactlyOnceWith("SPLDV metode eliminasi");

    view.rerender(<RelevanceDialog {...props} processing="edit" />);
    expect(
      screen.getByRole("button", { name: "Pakai saran: SPLDV metode substitusi" }),
    ).toBeDisabled();
    expect(screen.getByRole("button", { name: "Tetap buat soal" })).toBeDisabled();
  });
});

describe("ReviewDraftCard", () => {
  const handlers = () => ({
    onToggleAccept: vi.fn(),
    onEdit: vi.fn(),
    onCancelEdit: vi.fn(),
    onApply: vi.fn(),
    onDiscard: vi.fn(),
    onRestore: vi.fn(),
  });

  it("menandai kunci dengan teks, dan merender teks AI sebagai teks biasa", () => {
    const html = { ...first, body: '<img src=x onerror="alert(1)"> **tebal**' };
    const { container } = render(
      <ReviewDraftCard number={1} draft={html} decision="undecided" {...handlers()} />,
    );
    expect(screen.getByRole("heading", { level: 2, name: "Draf 1" })).toBeInTheDocument();
    expect(screen.getByText("Belum diputuskan")).toBeInTheDocument();
    expect(screen.getByText('<img src=x onerror="alert(1)"> **tebal**')).toBeInTheDocument();
    expect(container.querySelector("img")).toBeNull();
    const key = screen.getByText("5").closest("li");
    expect(key).toHaveTextContent("Kunci, kunci jawaban");
    expect(screen.getByRole("button", { name: "Terima" })).toHaveAttribute("aria-pressed", "false");
  });

  it("diterima memakai tombol toggle, dibuang dilipat dan bisa dikembalikan", async () => {
    const h = handlers();
    const { rerender } = render(
      <ReviewDraftCard number={2} draft={first} decision="accepted" {...h} />,
    );
    const accepted = screen.getByRole("button", { name: "Diterima" });
    expect(accepted).toHaveAttribute("aria-pressed", "true");
    await userEvent.click(accepted);
    expect(h.onToggleAccept).toHaveBeenCalledOnce();

    rerender(<ReviewDraftCard number={2} draft={first} decision="discarded" {...h} />);
    expect(screen.queryByText(first.body)).not.toBeInTheDocument();
    expect(screen.getByText("Dibuang")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Kembalikan" }));
    expect(h.onRestore).toHaveBeenCalledOnce();
  });

  it("mode Ubah memvalidasi sebelum Pakai perubahan dan mengirim draf baru", async () => {
    const h = handlers();
    render(<ReviewDraftCard number={1} draft={first} decision="undecided" editing {...h} />);
    expect(screen.getByText("Sedang diubah")).toBeInTheDocument();
    const body = screen.getByLabelText("Teks soal");
    await userEvent.clear(body);
    await userEvent.click(screen.getByRole("button", { name: "Pakai perubahan" }));
    expect(screen.getByText("Teks soal wajib diisi")).toBeInTheDocument();
    expect(h.onApply).not.toHaveBeenCalled();

    await userEvent.type(body, "Soal baru");
    await userEvent.click(screen.getAllByRole("radio", { name: "Jadikan kunci" })[0]!);
    await userEvent.click(screen.getByRole("button", { name: "Pakai perubahan" }));
    expect(h.onApply).toHaveBeenCalledOnce();
    const applied = h.onApply.mock.calls[0]![0];
    expect(applied.body).toBe("Soal baru");
    expect(applied.options.map((o: { is_correct: boolean }) => o.is_correct)).toEqual([
      true,
      false,
      false,
      false,
    ]);
  });
});

describe("ReviewDraftCard bergambar", () => {
  const handlers = () => ({
    onToggleAccept: vi.fn(),
    onEdit: vi.fn(),
    onCancelEdit: vi.fn(),
    onApply: vi.fn(),
    onDiscard: vi.fn(),
    onRestore: vi.fn(),
    onRemoveImage: vi.fn(),
  });

  it("menampilkan gambar soal, peringatannya, dan Hapus gambar; opsi tetap teks", async () => {
    const h = handlers();
    const { container } = render(
      <ReviewDraftCard number={3} draft={figureDraft} decision="undecided" {...h} />,
    );
    const image = screen.getByRole("img", { name: "Gambar draf 3" });
    expect(image).toHaveAttribute("src", FIGURE_URL);
    expect(container.querySelectorAll("img")).toHaveLength(1);
    expect(container.querySelector("svg image, object, embed, iframe")).toBeNull();
    expect(
      screen.getByText("Periksa gambarnya: ukuran, sudut, dan label bisa keliru."),
    ).toBeInTheDocument();
    const list = screen.getByRole("list", { name: "Pilihan jawaban draf 3" });
    expect(within(list).queryByRole("img")).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "Hapus gambar" }));
    expect(h.onRemoveImage).toHaveBeenCalledOnce();
    expect(h.onDiscard).not.toHaveBeenCalled();
  });

  it("tanpa gambar tidak ada peringatan maupun tombol Hapus gambar", () => {
    render(
      <ReviewDraftCard
        number={1}
        draft={withoutImage(figureDraft)}
        decision="undecided"
        {...handlers()}
      />,
    );
    expect(screen.queryByRole("img")).toBeNull();
    expect(screen.queryByText(/Periksa gambarnya/)).toBeNull();
    expect(screen.queryByRole("button", { name: "Hapus gambar" })).toBeNull();
  });

  it("mode Ubah mempertahankan gambar pada draf yang dipakai", async () => {
    const h = handlers();
    render(<ReviewDraftCard number={1} draft={figureDraft} decision="undecided" editing {...h} />);
    expect(screen.getByRole("img", { name: "Gambar draf 1" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Hapus gambar" })).toBeNull();
    const body = screen.getByLabelText("Teks soal");
    await userEvent.clear(body);
    await userEvent.type(body, "Teks baru");
    await userEvent.click(screen.getByRole("button", { name: "Pakai perubahan" }));
    expect(h.onApply).toHaveBeenCalledWith(
      expect.objectContaining({ body: "Teks baru", image_key: figureDraft.image_key }),
    );
  });
});

describe("ReviewSaveBar", () => {
  it("nonaktif tanpa draf diterima, lalu menulis jumlah dan rentang nomor", async () => {
    const onSave = vi.fn();
    const { rerender } = render(
      <ReviewSaveBar acceptedCount={0} startNumber={13} onSave={onSave} />,
    );
    expect(screen.getByRole("button", { name: "Simpan ke room" })).toBeDisabled();
    expect(screen.getByText(AI_SAVE_NEED_ONE)).toBeInTheDocument();

    rerender(<ReviewSaveBar acceptedCount={3} startNumber={13} onSave={onSave} />);
    expect(
      screen.getByText(/3 soal ditambahkan di akhir daftar \(soal 13–15\)/),
    ).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Simpan ke room · 3 soal" }));
    expect(onSave).toHaveBeenCalledOnce();

    rerender(
      <ReviewSaveBar
        acceptedCount={3}
        startNumber={13}
        disabledReason="Draf tidak bisa disimpan karena room sudah aktif."
        onSave={onSave}
      />,
    );
    expect(screen.getByRole("button", { name: "Simpan ke room · 3 soal" })).toBeDisabled();
  });
});
