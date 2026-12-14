import type { Meta, StoryObj } from "@storybook/react-vite";
import { screen, userEvent } from "storybook/test";

import { ApiError, type AiConnectionFailure, type AiTestResponse } from "@/api/client";
import { CONNECTION_FAILURE_MESSAGES } from "@/lib/admin/ai";

import { AiConfigForm, type AiConfigFormProps } from "./AiConfigForm";
import { activeConfig, customConfig, notConfigured, secretMissing } from "./fixtures";

const TESTED_AT = "2026-11-28T02:10:00Z";

const withModels: AiTestResponse = {
  ok: true,
  model_list_available: true,
  models: ["model-a", "model-b"],
  model_verified: false,
  tested_at: TESTED_AT,
};

// Typed as the props so stories can override them with other signatures.
const okTest: AiConfigFormProps["onTest"] = async () => withModels;
const noop: AiConfigFormProps["onSave"] & AiConfigFormProps["onDelete"] = async () => undefined;

const failWith = (reason: AiConnectionFailure) => async (): Promise<AiTestResponse> => {
  throw new ApiError(422, {
    code: "AI_CONNECTION_FAILED",
    message: CONNECTION_FAILURE_MESSAGES[reason],
    reason,
  });
};

async function chooseProvider(label: string) {
  await userEvent.click(await screen.findByRole("combobox", { name: "Penyedia AI" }));
  await userEvent.click(await screen.findByRole("option", { name: label }));
}

async function testWithKey(key: string) {
  await userEvent.type(await screen.findByLabelText("API key"), key);
  await userEvent.click(screen.getByRole("button", { name: "Uji koneksi" }));
}

const meta = {
  title: "Admin/AI/AiConfigForm",
  component: AiConfigForm,
  args: {
    config: notConfigured,
    onTest: okTest,
    onSave: noop,
    onDelete: noop,
  },
} satisfies Meta<typeof AiConfigForm>;

export default meta;
type Story = StoryObj<typeof meta>;

/** Artboard A: hanya Penyedia AI yang bisa diisi. */
export const BelumDikonfigurasi: Story = {};

/** Artboard B: uji berhasil, daftar model terisi, simpan menunggu persetujuan. */
export const UjiKoneksiBerhasil: Story = {
  play: async () => {
    await chooseProvider("Claude (Anthropic)");
    await testWithKey("kunci-contoh-penyedia");
  },
};

/** Artboard C: Custom, model diketik manual lalu diuji lagi. */
export const CustomModelManual: Story = {
  args: {
    onTest: async (body) => ({
      ok: true,
      model_list_available: false,
      model_verified: Boolean(body.model),
      tested_at: TESTED_AT,
    }),
  },
  play: async () => {
    await chooseProvider("Custom (kompatibel OpenAI)");
    await userEvent.type(
      await screen.findByLabelText("Alamat endpoint"),
      "https://ai.contoh.com/v1",
    );
    await testWithKey("kunci-contoh-penyedia");
  },
};

/** Artboard D: tersimpan dan aktif; key tersamar, persetujuan terkunci. */
export const Aktif: Story = { args: { config: activeConfig } };

/** Custom tersimpan: tidak ada informasi harga, batas token bulanan 2 juta. */
export const CustomTersimpan: Story = { args: { config: customConfig } };

/** S20: sakelar gambar soal sudah dinyalakan super admin. */
export const GambarSoalDiizinkan: Story = {
  args: { config: { ...activeConfig, figures_enabled: true } },
};

/** Artboard G: enam penyebab uji koneksi gagal. */
export const UjiGagalKeySalah: Story = {
  args: { onTest: failWith("invalid_key") },
  play: async () => {
    await chooseProvider("OpenAI");
    await testWithKey("kunci-contoh-salah");
  },
};
export const UjiGagalSaldoHabis: Story = {
  ...UjiGagalKeySalah,
  args: { onTest: failWith("quota_exceeded") },
};
export const UjiGagalEndpoint: Story = {
  ...UjiGagalKeySalah,
  args: { onTest: failWith("unreachable") },
};
export const UjiGagalBukanOpenAI: Story = {
  ...UjiGagalKeySalah,
  args: { onTest: failWith("not_openai_compatible") },
};
export const UjiGagalWaktuHabis: Story = {
  ...UjiGagalKeySalah,
  args: { onTest: failWith("timeout") },
};
export const UjiGagalModelTidakAda: Story = {
  ...UjiGagalKeySalah,
  args: { onTest: failWith("model_not_found") },
};
export const UjiGagalModelTidakBisaDipakai: Story = {
  ...UjiGagalKeySalah,
  args: { onTest: failWith("model_unsupported") },
};
export const SedangMenguji: Story = {
  ...UjiGagalKeySalah,
  args: { onTest: () => new Promise<AiTestResponse>(() => undefined) },
};

/** Artboard H: konfirmasi ganti penyedia. */
export const DialogGantiPenyedia: Story = {
  args: { config: activeConfig },
  play: async () => {
    await chooseProvider("OpenAI");
  },
};

/** Artboard H: konfirmasi hapus konfigurasi (destruktif). */
export const DialogHapus: Story = {
  args: { config: activeConfig },
  play: async () => {
    await userEvent.click(await screen.findByRole("button", { name: "Hapus konfigurasi" }));
  },
};

/** Simpan ditolak server karena belum ada uji yang cocok. */
export const SimpanDitolak: Story = {
  args: {
    config: activeConfig,
    onSave: async () => {
      throw new ApiError(409, {
        code: "AI_NOT_VERIFIED",
        message: "Uji koneksi dulu sebelum menyimpan.",
      });
    },
  },
  play: async () => {
    const limit = await screen.findByLabelText("Batas buat soal per guru per hari");
    await userEvent.clear(limit);
    await userEvent.type(limit, "10");
    await userEvent.click(screen.getByRole("button", { name: "Simpan perubahan" }));
  },
};

/** AI_SECRET_KEY kosong di server: seluruh form terkunci. */
export const KunciEnkripsiBelumDiatur: Story = { args: { config: secretMissing } };
