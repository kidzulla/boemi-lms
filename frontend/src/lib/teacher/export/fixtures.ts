import type { RoomItem, SchoolLetterhead, TeacherQuestion } from "@/api/client";

import type { PreparedImage } from "./images";

/**
 * Sample data for the export tests and stories. School, teacher and
 * questions are made up for this project.
 */

export const sampleLetterhead: SchoolLetterhead = {
  name: "SMP Contoh Nusantara",
  npsn: "00000000",
  address: "Jl. Pendidikan No. 1, Kota Contoh 00000",
  phone: "(000) 000-0000",
  logo_url: null,
};

export const sampleRoom: Pick<RoomItem, "id" | "code" | "title" | "subject" | "duration_minutes"> =
  {
    id: "r-1",
    code: "K7M4QX",
    title: "Penilaian Harian 2: Bilangan Bulat dan Pecahan",
    subject: { id: "s-mtk", name: "Matematika" },
    duration_minutes: 60,
  };

type Draft = {
  body: string;
  options: string[];
  /** Index of the key; `null` leaves the question without one. */
  key: number | null;
  imageUrl?: string;
};

const DRAFTS: Draft[] = [
  {
    body: "Suhu di puncak sebuah gunung pada pagi hari adalah −4 °C. Pada siang hari suhunya naik 11 °C. Suhu di puncak gunung pada siang hari adalah … °C.",
    options: ["−15", "−7", "7", "15"],
    key: 2,
  },
  { body: "Hasil dari 18 − (−7) + (−12) adalah …", options: ["−1", "13", "23", "37"], key: 1 },
  {
    body: "Sebuah kapal selam berada 45 m di bawah permukaan laut, lalu naik 18 m. Posisi kapal selam sekarang adalah …",
    options: [
      "63 m di bawah permukaan laut",
      "27 m di bawah permukaan laut",
      "27 m di atas permukaan laut",
      "63 m di atas permukaan laut",
    ],
    key: 1,
  },
  {
    body: "Pecahan yang senilai dengan 3/4 adalah …",
    options: ["6/9", "9/12", "12/15", "15/18"],
    key: 1,
  },
  {
    body: "Ibu membeli 2 1/2 kg gula, lalu memakai 3/4 kg untuk membuat kue. Sisa gula Ibu adalah … kg.",
    options: ["1 1/4", "1 1/2", "1 3/4", "2 1/4"],
    key: 2,
  },
  {
    body: "Urutan bilangan −3, 5, −8, 0, 2 dari yang terkecil ke yang terbesar adalah …",
    options: ["−8, −3, 0, 2, 5", "−3, −8, 0, 2, 5", "0, 2, −3, 5, −8", "5, 2, 0, −3, −8"],
    key: 0,
  },
  {
    body: "Hasil dari 2/3 × 9/10 adalah …",
    options: ["3/5", "11/13", "18/13", "27/20"],
    key: 0,
  },
  {
    body: "Bentuk desimal dari 3/8 adalah …",
    options: ["0,125", "0,375", "0,38", "0,83"],
    key: 1,
  },
];

/** `count` questions cycling through the drafts, positions 1..count. */
export function sampleQuestions(count = 20, overrides: Partial<Draft>[] = []): TeacherQuestion[] {
  return Array.from({ length: count }, (_, index) => {
    const draft = { ...DRAFTS[index % DRAFTS.length], ...overrides[index] } as Draft;
    return {
      id: `q-${index + 1}`,
      position: index + 1,
      body: draft.body,
      image_key: draft.imageUrl ? `questions/q-${index + 1}.webp` : null,
      image_url: draft.imageUrl ?? null,
      thumb_url: null,
      options: draft.options.map((body, i) => ({
        id: `q-${index + 1}-o-${i + 1}`,
        position: i + 1,
        body,
        image_key: null,
        image_url: null,
        thumb_url: null,
        is_correct: draft.key === i,
      })),
    };
  });
}

/** 1×1 PNG, enough for the builders to embed something real. */
const PIXEL_PNG =
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";

export function sampleImage(width = 320, height = 130): PreparedImage {
  const binary = atob(PIXEL_PNG);
  const bytes = Uint8Array.from(binary, (ch) => ch.charCodeAt(0));
  return { dataUrl: `data:image/png;base64,${PIXEL_PNG}`, bytes, type: "png", width, height };
}
