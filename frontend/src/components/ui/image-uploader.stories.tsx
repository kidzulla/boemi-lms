import type { Meta, StoryObj } from "@storybook/react-vite";

import { ImageUploader } from "./image-uploader";

const LOGO =
  "data:image/svg+xml;utf8," +
  encodeURIComponent(
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect width="64" height="64" rx="12" fill="%231f5c4a"/></svg>',
  );

const meta = {
  title: "UI/ImageUploader",
  component: ImageUploader,
  args: {
    label: "Logo (opsional)",
    kind: "logo",
    value: null,
    emptyText: "Belum ada logo",
    hint: "Tanpa logo, inisial sekolah yang tampil. Favicon dibuat otomatis dari logo.",
    onUpload: () => undefined,
    onRemove: () => undefined,
  },
} satisfies Meta<typeof ImageUploader>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Empty: Story = {};
/** Pilih file di zona unggah: status "Mengecilkan gambar…" tampil selama kompresi. */
export const Compressing: Story = {
  args: { uploading: false },
  render: (args) => <ImageUploader {...args} />,
};
export const Uploading: Story = { args: { uploading: true } };
export const FailedFormat: Story = { args: { error: "Format harus JPG, PNG, atau WebP" } };
export const FailedSize: Story = { args: { error: "Maksimal 2 MB" } };
export const Filled: Story = {
  args: { value: { url: LOGO, name: "logo.webp", sizeLabel: "512 × 512 · 24 KB" } },
};
export const Background: Story = {
  args: {
    label: "Gambar latar halaman login (opsional)",
    kind: "background",
    emptyText: "Belum ada gambar latar",
    hint: "Disarankan 1920 × 1080 piksel.",
  },
};
export const Question: Story = {
  args: {
    label: "Gambar soal (opsional)",
    kind: "question",
    emptyText: "Belum ada gambar",
    hint: "JPG/PNG/WebP maks 2 MB; dikecilkan ke 1600 px.",
  },
};
export const QuestionCompact: Story = {
  args: { label: "Gambar opsi A", kind: "question", compact: true, emptyText: "Tanpa gambar" },
};
export const QuestionCompactFilled: Story = {
  args: {
    label: "Gambar opsi A",
    kind: "question",
    compact: true,
    value: { url: LOGO, name: "segitiga.webp", sizeLabel: "400 × 300 · 18 KB" },
  },
};
