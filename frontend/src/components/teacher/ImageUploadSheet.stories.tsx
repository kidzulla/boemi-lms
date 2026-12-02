import type { Meta, StoryObj } from "@storybook/react-vite";

import type { ImageUploadResponse } from "@/api/client";
import { ImageUploadSheet } from "./ImageUploadSheet";

const IMG =
  "data:image/svg+xml;utf8," +
  encodeURIComponent(
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 40"><rect width="64" height="40" fill="%23dbe6fe"/><circle cx="20" cy="20" r="10" fill="%232f6bed"/></svg>',
  );

const image: ImageUploadResponse = {
  image_key: "questions/demo",
  url: IMG,
  thumb_url: IMG,
  width: 1600,
  height: 1000,
  bytes: 310 * 1024,
  expires_at: "2026-11-18T09:00:00Z",
};

const meta = {
  title: "Teacher/ImageUploadSheet",
  component: ImageUploadSheet,
  args: {
    open: true,
    onOpenChange: () => undefined,
    target: { kind: "question" },
    upload: async () => {
      await new Promise((r) => setTimeout(r, 800));
      return image;
    },
    onUse: () => undefined,
  },
} satisfies Meta<typeof ImageUploadSheet>;

export default meta;
type Story = StoryObj<typeof meta>;

export const PilihGambarSoal: Story = {};
export const PilihGambarOpsi: Story = { args: { target: { kind: "option", letter: "C" } } };
export const Mengecilkan: Story = {
  args: { initialState: { step: "working", phase: "compressing", fileName: "usus-besar.jpg" } },
};
export const Mengunggah: Story = {
  args: { initialState: { step: "working", phase: "uploading", fileName: "usus-besar.jpg" } },
};
export const FormatDitolak: Story = {
  args: {
    initialState: {
      step: "error",
      fileName: "usus-besar.heic",
      message: "Format HEIC belum didukung. Pakai JPG, PNG, atau WebP.",
    },
  },
};
export const Terunggah: Story = {
  args: {
    initialState: {
      step: "done",
      fileName: "usus-besar.jpg",
      sizeLabel: "4,2 MB → 310 KB setelah dikecilkan otomatis",
      previewUrl: IMG,
      image,
    },
  },
};
export const BottomSheetHP: Story = { globals: { viewport: { value: "mobile1" } } };
