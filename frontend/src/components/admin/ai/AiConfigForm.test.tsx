import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import { ApiError, type AiTestResponse } from "@/api/client";

import { AiConfigForm, type AiConfigFormProps } from "./AiConfigForm";
import { activeConfig, customConfig, notConfigured, secretMissing } from "./fixtures";

const KEY = "kunci-contoh-penyedia-0123456789";

const tested = (extra: Partial<AiTestResponse> = {}): AiTestResponse => ({
  ok: true,
  model_list_available: true,
  models: ["model-a", "model-b"],
  model_verified: false,
  tested_at: "2026-11-28T02:10:00Z",
  ...extra,
});

function setup(props: Partial<AiConfigFormProps> = {}) {
  const handlers = {
    onTest: vi.fn<AiConfigFormProps["onTest"]>().mockResolvedValue(tested()),
    onSave: vi.fn<AiConfigFormProps["onSave"]>().mockResolvedValue(undefined),
    onDelete: vi.fn<AiConfigFormProps["onDelete"]>().mockResolvedValue(undefined),
  };
  render(<AiConfigForm config={notConfigured} {...handlers} {...props} />);
  return { user: userEvent.setup(), ...handlers };
}

const saveButton = (name = "Simpan perubahan") => screen.getByRole("button", { name });

describe("AiConfigForm", () => {
  it("keeps everything but the provider disabled before a provider is chosen", () => {
    setup();
    expect(screen.getByRole("combobox", { name: "Penyedia AI" })).toBeEnabled();
    expect(screen.getByLabelText("API key")).toBeDisabled();
    expect(screen.getByRole("button", { name: "Uji koneksi" })).toBeDisabled();
    expect(screen.getByLabelText("Batas buat soal per guru per hari")).toBeDisabled();
    for (const box of screen.getAllByRole("checkbox")) expect(box).toBeDisabled();
    expect(saveButton("Simpan dan aktifkan")).toBeDisabled();
    expect(screen.queryByRole("heading", { name: "Hapus konfigurasi" })).not.toBeInTheDocument();
  });

  it("locks the whole form when the server has no AI_SECRET_KEY", () => {
    setup({ config: secretMissing });
    expect(screen.getByRole("combobox", { name: "Penyedia AI" })).toBeDisabled();
    expect(saveButton("Simpan dan aktifkan")).toBeDisabled();
  });

  it("shows a saved key only as its masked hint with consent locked", () => {
    setup({ config: activeConfig });
    expect(screen.getByText("sk-…a1b2")).toBeInTheDocument();
    expect(screen.queryByLabelText("API key")).not.toBeInTheDocument();
    const consent = screen.getByRole("checkbox", { name: /Saya memahami/ });
    expect(consent).toBeChecked();
    expect(consent).toBeDisabled();
    expect(
      screen.getByText(/^Disetujui Operator Sekolah pada .+ untuk penyedia Claude \(Anthropic\)\./),
    ).toBeInTheDocument();
    expect(saveButton()).toBeDisabled();
  });

  it("saves limits without a new test and without resending key or consent", async () => {
    const { user, onSave, onTest } = setup({ config: activeConfig });
    const limit = screen.getByLabelText("Batas buat soal per guru per hari");
    await user.clear(limit);
    await user.type(limit, "12");
    // The monthly limit is typed in millions of tokens: 1.5 = 1,500,000.
    await user.type(screen.getByLabelText("Batas token per bulan (opsional)"), "1.5");
    await user.click(saveButton());

    expect(onTest).not.toHaveBeenCalled();
    expect(onSave).toHaveBeenCalledWith({
      provider: "anthropic",
      base_url: undefined,
      model: "model-a",
      api_key: undefined,
      daily_limit: 12,
      max_questions_per_request: 30,
      monthly_token_limit: 1500000,
      figures_enabled: false,
      consent: undefined,
    });
  });

  it("saves the question-figure switch alone, off by default, and never with a key change", async () => {
    const { user, onSave, onTest } = setup({ config: activeConfig });
    const figures = screen.getByRole("checkbox", { name: "Izinkan AI membuat gambar soal" });
    expect(figures).not.toBeChecked();
    expect(figures).toHaveAccessibleDescription(
      "Gambar berupa diagram sederhana, misalnya bangun datar atau grafik. Soal bergambar memakai lebih banyak token. Guru tetap memilih sendiri di setiap permintaan.",
    );
    expect(saveButton()).toBeDisabled();
    await user.click(figures);
    await user.click(saveButton());
    expect(onTest).not.toHaveBeenCalled();
    expect(onSave).toHaveBeenLastCalledWith(
      expect.objectContaining({ figures_enabled: true, daily_limit: 5, consent: undefined }),
    );

    // Batal restores the saved value.
    await user.click(figures);
    await user.click(screen.getByRole("button", { name: "Batal" }));
    expect(figures).not.toBeChecked();

    // Replacing the key leaves the switch to the server ("not sent = unchanged").
    await user.click(screen.getByRole("button", { name: "Ganti API key" }));
    const dialog = await screen.findByRole("dialog");
    await user.type(within(dialog).getByLabelText("API key"), KEY);
    await user.click(within(dialog).getByRole("button", { name: "Uji dan simpan" }));
    await waitFor(() => expect(onSave).toHaveBeenCalledTimes(2));
    expect(onSave.mock.calls[1]![0]).not.toHaveProperty("figures_enabled");
  });

  it("shows a switch the school already turned on, and keeps it locked before a provider is chosen", () => {
    const { unmount } = render(
      <AiConfigForm
        config={{ ...activeConfig, figures_enabled: true }}
        onTest={vi.fn()}
        onSave={vi.fn()}
        onDelete={vi.fn()}
      />,
    );
    expect(screen.getByRole("checkbox", { name: "Izinkan AI membuat gambar soal" })).toBeChecked();
    unmount();
    setup();
    expect(screen.getByRole("checkbox", { name: "Izinkan AI membuat gambar soal" })).toBeDisabled();
  });

  it("saves a changed question limit alone and keeps it when the key is replaced", async () => {
    const { user, onSave, onTest } = setup({
      config: { ...activeConfig, max_questions_per_request: 20 },
    });
    const limit = screen.getByLabelText("Batas jumlah soal sekali buat");
    expect(limit).toHaveValue(20);
    expect(limit).toHaveAttribute("max", "50");
    await user.clear(limit);
    expect(saveButton()).toBeDisabled();
    await user.type(limit, "50");
    await user.click(saveButton());
    expect(onTest).not.toHaveBeenCalled();
    expect(onSave).toHaveBeenLastCalledWith(
      expect.objectContaining({ daily_limit: 5, max_questions_per_request: 50 }),
    );

    await user.click(screen.getByRole("button", { name: "Ganti API key" }));
    const dialog = await screen.findByRole("dialog");
    await user.type(within(dialog).getByLabelText("API key"), KEY);
    await user.click(within(dialog).getByRole("button", { name: "Uji dan simpan" }));
    await waitFor(() => expect(onSave).toHaveBeenCalledTimes(2));
    expect(onSave).toHaveBeenLastCalledWith(
      expect.objectContaining({ api_key: KEY, max_questions_per_request: 20 }),
    );
  });

  it("shows a saved monthly limit in millions and has no price fields", () => {
    setup({ config: customConfig });
    expect(screen.getByLabelText("Batas token per bulan (opsional)")).toHaveValue(2);
    expect(screen.getByText("juta token")).toBeInTheDocument();
    expect(screen.queryByLabelText(/Harga per 1 juta token/)).not.toBeInTheDocument();
    expect(
      screen.getByText(
        "Tidak ada informasi harga untuk model ini. Halaman Pemakaian hanya menampilkan jumlah token.",
      ),
    ).toBeInTheDocument();
  });

  it("names the built-in price of a listed model", () => {
    setup({ config: activeConfig });
    expect(
      screen.getByText(
        "Perkiraan biaya memakai harga bawaan aplikasi: US$2,00 per 1 juta token masuk dan US$10,00 per 1 juta token keluar.",
      ),
    ).toBeInTheDocument();
  });

  it("requires a successful test with the same model before a changed model can be saved", async () => {
    const { user, onTest, onSave } = setup({ config: customConfig });
    onTest.mockResolvedValue(
      tested({ model_list_available: false, models: null, model_verified: true }),
    );
    const model = screen.getByRole("textbox", { name: "Model" });
    await user.clear(model);
    await user.type(model, "model-baru");

    expect(saveButton()).toBeDisabled();
    expect(
      screen.getByText("Konfigurasi baru bisa disimpan setelah uji koneksi berhasil."),
    ).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Uji koneksi" }));
    // The stored key is reused: no key leaves the browser.
    expect(onTest).toHaveBeenCalledWith({
      provider: "custom",
      base_url: "https://ai.contoh.com/v1",
      api_key: undefined,
      model: "model-baru",
    });
    expect(
      await screen.findByText("Terhubung. Pilih model yang akan dipakai guru."),
    ).toBeInTheDocument();
    expect(saveButton()).toBeEnabled();

    // Editing the model after the test invalidates it again (FR-80).
    await user.type(model, "-2");
    expect(saveButton()).toBeDisabled();
    await user.clear(model);
    await user.type(model, "model-baru");
    await user.click(saveButton());
    expect(onSave).toHaveBeenCalledWith(
      expect.objectContaining({ model: "model-baru", api_key: undefined, consent: undefined }),
    );
  });

  it("asks for a typed model when a Custom endpoint was tested without one", async () => {
    const { user, onTest } = setup({ config: { ...customConfig, model: "" } });
    onTest.mockResolvedValue(tested({ model_list_available: false, models: null }));
    await user.click(screen.getByRole("button", { name: "Uji koneksi" }));
    expect(
      await screen.findByText(
        "Penyedia ini tidak memberikan daftar model. Ketik nama model, lalu uji koneksi lagi.",
      ),
    ).toBeInTheDocument();
    expect(saveButton()).toBeDisabled();
  });

  it("shows the reason when the connection test fails and clears it on edit", async () => {
    const { user, onTest } = setup({ config: customConfig });
    onTest.mockRejectedValue(
      new ApiError(422, {
        code: "AI_CONNECTION_FAILED",
        message: "Endpoint tidak bisa dihubungi. Periksa alamatnya dan koneksi internet server.",
        reason: "unreachable",
      }),
    );
    await user.click(screen.getByRole("button", { name: "Uji koneksi" }));
    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("Endpoint tidak bisa dihubungi.");

    await user.type(screen.getByLabelText("Alamat endpoint"), "x");
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("puts server field errors next to their fields", async () => {
    const { user, onSave } = setup({ config: activeConfig });
    onSave.mockRejectedValue(
      new ApiError(422, {
        code: "VALIDATION_ERROR",
        message: "Isi antara 1 dan 50",
        fields: [{ field: "daily_limit", message: "Isi antara 1 dan 50" }],
      }),
    );
    const limit = screen.getByLabelText("Batas buat soal per guru per hari");
    await user.clear(limit);
    await user.type(limit, "99");
    await user.click(saveButton());
    expect(await screen.findByText("Isi antara 1 dan 50")).toBeInTheDocument();
    expect(limit).toHaveAttribute("aria-invalid", "true");
  });

  it("shows the server message when the save is not verified", async () => {
    const { user, onSave } = setup({ config: activeConfig });
    onSave.mockRejectedValue(
      new ApiError(409, {
        code: "AI_NOT_VERIFIED",
        message: "Uji koneksi dulu sebelum menyimpan.",
      }),
    );
    const limit = screen.getByLabelText("Batas buat soal per guru per hari");
    await user.clear(limit);
    await user.type(limit, "9");
    await user.click(saveButton());
    expect(await screen.findByText("Uji koneksi dulu sebelum menyimpan.")).toBeInTheDocument();
  });

  it("restores the saved values with Batal", async () => {
    const { user } = setup({ config: activeConfig });
    const limit = screen.getByLabelText("Batas buat soal per guru per hari");
    await user.clear(limit);
    await user.type(limit, "30");
    expect(saveButton()).toBeEnabled();
    await user.click(screen.getByRole("button", { name: "Batal" }));
    expect(limit).toHaveValue(5);
    expect(saveButton()).toBeDisabled();
  });

  it("tests a replacement key against the saved connection, then saves it", async () => {
    const { user, onTest, onSave } = setup({ config: activeConfig });
    await user.click(screen.getByRole("button", { name: "Ganti API key" }));
    const dialog = await screen.findByRole("dialog");
    await user.type(within(dialog).getByLabelText("API key"), KEY);
    await user.click(within(dialog).getByRole("button", { name: "Uji dan simpan" }));

    await waitFor(() => expect(onSave).toHaveBeenCalledTimes(1));
    expect(onTest).toHaveBeenCalledWith({
      provider: "anthropic",
      base_url: undefined,
      api_key: KEY,
      model: undefined,
    });
    expect(onSave).toHaveBeenCalledWith(
      expect.objectContaining({ provider: "anthropic", model: "model-a", api_key: KEY }),
    );
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  });

  it("keeps the old key when the replacement fails its test", async () => {
    const { user, onTest, onSave } = setup({ config: activeConfig });
    onTest.mockRejectedValue(
      new ApiError(422, {
        code: "AI_CONNECTION_FAILED",
        message: "API key tidak diterima penyedia. Periksa lagi key-nya.",
        reason: "invalid_key",
      }),
    );
    await user.click(screen.getByRole("button", { name: "Ganti API key" }));
    const dialog = await screen.findByRole("dialog");
    await user.type(within(dialog).getByLabelText("API key"), KEY);
    await user.click(within(dialog).getByRole("button", { name: "Uji dan simpan" }));
    expect(
      await within(dialog).findByText("API key tidak diterima penyedia. Periksa lagi key-nya."),
    ).toBeInTheDocument();
    expect(onSave).not.toHaveBeenCalled();
  });

  it("deletes only after the destructive confirmation", async () => {
    const { user, onDelete } = setup({ config: activeConfig });
    await user.click(screen.getByRole("button", { name: "Hapus konfigurasi" }));
    const dialog = await screen.findByRole("alertdialog");
    expect(within(dialog).getByText(/Catatan pemakaian tetap tersimpan\./)).toBeInTheDocument();
    expect(onDelete).not.toHaveBeenCalled();
    await user.click(within(dialog).getByRole("button", { name: "Hapus konfigurasi" }));
    await waitFor(() => expect(onDelete).toHaveBeenCalledTimes(1));
  });

  it("asks for the key again when a saved Custom endpoint is edited", async () => {
    const { user, onTest } = setup({ config: customConfig });
    onTest.mockResolvedValue(
      tested({ model_list_available: false, models: null, model_verified: true }),
    );
    expect(screen.queryByLabelText("API key")).not.toBeInTheDocument();

    const endpoint = screen.getByLabelText("Alamat endpoint");
    await user.clear(endpoint);
    await user.type(endpoint, "https://lain.contoh.com/v1");
    // Another endpoint is another recipient: the saved key is not offered.
    const key = screen.getByLabelText("API key");
    expect(screen.queryByText("sk-…a1b2")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Uji koneksi" })).toBeDisabled();

    await user.type(key, KEY);
    await user.click(screen.getByRole("button", { name: "Uji koneksi" }));
    expect(onTest).toHaveBeenCalledWith({
      provider: "custom",
      base_url: "https://lain.contoh.com/v1",
      api_key: KEY,
      model: "model-sekolah",
    });
    await screen.findByText("Terhubung. Pilih model yang akan dipakai guru.");
    expect(saveButton()).toBeEnabled();
  });

  it("does not save an emptied daily limit", async () => {
    const { user } = setup({ config: activeConfig });
    await user.clear(screen.getByLabelText("Batas buat soal per guru per hari"));
    expect(saveButton()).toBeDisabled();
  });

  it("closes the dialog and shows the error when deleting fails", async () => {
    const { user, onDelete } = setup({ config: activeConfig });
    onDelete.mockRejectedValue(
      new ApiError(500, { code: "INTERNAL_ERROR", message: "Terjadi kesalahan di server." }),
    );
    await user.click(screen.getByRole("button", { name: "Hapus konfigurasi" }));
    const dialog = await screen.findByRole("alertdialog");
    await user.click(within(dialog).getByRole("button", { name: "Hapus konfigurasi" }));
    await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());
    expect(screen.getByText("Terjadi kesalahan di server.")).toBeInTheDocument();
  });

  it("never renders the key it was given back into the page", async () => {
    const { user } = setup({ config: activeConfig });
    await user.click(screen.getByRole("button", { name: "Ganti API key" }));
    const dialog = await screen.findByRole("dialog");
    const field = within(dialog).getByLabelText("API key");
    await user.type(field, KEY);
    expect(field).toHaveAttribute("type", "password");
    expect(screen.queryByText(KEY)).not.toBeInTheDocument();
  });
});
