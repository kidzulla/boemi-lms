import { describe, expect, it } from "vitest";

import { sampleLetterhead, sampleQuestions, sampleRoom } from "./fixtures";
import { fontSlot, pdfCanDraw, splitRuns } from "./fonts";
import {
  buildSheetModel,
  cleanText,
  countMissingKeys,
  instructionText,
  keyTableRows,
  letterList,
  optionLayout,
  pdfBlock,
  pdfBlockPlace,
  sheetFileName,
  sheetImageUrls,
  type SheetInput,
} from "./model";

const input = (overrides: Partial<SheetInput> = {}): SheetInput => ({
  room: sampleRoom,
  questions: sampleQuestions(8),
  letterhead: sampleLetterhead,
  teacherName: "Rina Kartika, S.Pd.",
  options: { columns: 1, withKey: true },
  ...overrides,
});

describe("buildSheetModel", () => {
  it("fills the header from the room, the teacher, and the letterhead", () => {
    const model = buildSheetModel(input());
    expect(model.school).toEqual({
      name: "SMP Contoh Nusantara",
      contactLine: "Jl. Pendidikan No. 1, Kota Contoh 00000 · Telp. (000) 000-0000",
      npsnLine: "NPSN 00000000",
      logoUrl: null,
    });
    expect(model.title).toBe("Penilaian Harian 2: Bilangan Bulat dan Pecahan");
    expect(model.subject).toBe("Matematika");
    expect(model.teacher).toBe("Rina Kartika, S.Pd.");
    expect(model.questionCountLabel).toBe("8 butir pilihan ganda");
    expect(model.durationLabel).toBe("60 menit");
    expect(model.footer).toBe("Penilaian Harian 2: Bilangan Bulat dan Pecahan · Matematika");
    expect(model.keyFooter).toBe(
      "Kunci jawaban · Penilaian Harian 2: Bilangan Bulat dan Pecahan · Matematika",
    );
    expect(model.scoringNote).toBe("nilai = (jumlah jawaban benar ÷ 8) × 100.");
  });

  it("leaves out letterhead lines the school has not filled in", () => {
    const model = buildSheetModel(
      input({ letterhead: { name: "SMP Contoh", npsn: null, address: "  ", phone: null } }),
    );
    expect(model.school.contactLine).toBeNull();
    expect(model.school.npsnLine).toBeNull();
  });

  it("follows the teacher's order, not the array order, and letters options A–E", () => {
    const [first, second] = sampleQuestions(2);
    if (!first || !second) throw new Error("fixture");
    const shuffled = [
      { ...second, options: [...second.options].reverse() },
      { ...first, options: [...first.options].reverse() },
    ];
    const model = buildSheetModel(input({ questions: shuffled }));
    expect(model.questions.map((q) => q.number)).toEqual([1, 2]);
    expect(model.questions[0]?.body).toBe(first.body);
    expect(model.questions[0]?.options.map((o) => `${o.letter}. ${o.body}`)).toEqual([
      "A. −15",
      "B. −7",
      "C. 7",
      "D. 15",
    ]);
    expect(model.key).toEqual([
      { number: 1, letter: "C" },
      { number: 2, letter: "B" },
    ]);
  });

  it("omits the key when the teacher leaves it out", () => {
    const model = buildSheetModel(input({ options: { columns: 1, withKey: false } }));
    expect(model.key).toBeNull();
  });

  it("marks a draft question without a key as null", () => {
    const questions = sampleQuestions(3, [{}, { key: null }]);
    const model = buildSheetModel(input({ questions }));
    expect(model.key?.map((k) => k.letter)).toEqual(["C", null, "B"]);
    expect(countMissingKeys(questions)).toBe(1);
  });

  it("names the letters of the largest option count in the instruction", () => {
    const questions = sampleQuestions(2, [{ options: ["1", "2", "3", "4", "5"], key: 4 }]);
    expect(buildSheetModel(input({ questions })).instruction).toBe(instructionText(5));
    expect(letterList(2)).toBe("A atau B");
    expect(letterList(3)).toBe("A, B, atau C");
    expect(letterList(5)).toBe("A, B, C, D, atau E");
  });

  it("collects each image once, logo apart from question images", () => {
    const questions = sampleQuestions(3, [{ imageUrl: "/i/a" }, { imageUrl: "/i/a" }]);
    const third = questions[2];
    const option = third?.options[0];
    if (!third || !option) throw new Error("fixture");
    option.image_url = "/i/b";
    const model = buildSheetModel(
      input({ questions, letterhead: { ...sampleLetterhead, logo_url: "/logo" } }),
    );
    expect(sheetImageUrls(model)).toEqual({ logo: "/logo", photos: ["/i/a", "/i/b"] });
  });
});

describe("optionLayout", () => {
  const options = (...bodies: string[]) => bodies.map((body) => ({ body, imageUrl: null }));

  it("puts short options side by side", () => {
    expect(optionLayout(options("−15", "−7", "7", "15"), 1)).toBe("inline");
    expect(optionLayout(options("6/9", "9/12", "12/15", "15/18"), 2)).toBe("inline");
  });

  it("stacks options that are long for the column", () => {
    expect(optionLayout(options("27 m di bawah permukaan laut", "a", "b", "c"), 1)).toBe("stacked");
    // Fits four across on a full-width page, not in half the width.
    expect(optionLayout(options("12,5 meter", "a", "b", "c"), 1)).toBe("inline");
    expect(optionLayout(options("12,5 meter", "a", "b", "c"), 2)).toBe("stacked");
  });

  it("stacks options with an image or a line break", () => {
    expect(optionLayout([{ body: "a", imageUrl: "/i/x" }, ...options("b")], 1)).toBe("stacked");
    expect(optionLayout(options("a\nb", "c"), 1)).toBe("stacked");
  });
});

describe("keyTableRows", () => {
  it("runs down each column pair", () => {
    const key = Array.from({ length: 10 }, (_, i) => ({ number: i + 1, letter: "A" }));
    const rows = keyTableRows(key);
    expect(rows).toHaveLength(3);
    expect(rows[0]?.map((e) => e?.number ?? null)).toEqual([1, 4, 7, 10]);
    expect(rows[2]?.map((e) => e?.number ?? null)).toEqual([3, 6, 9, null]);
  });
});

describe("sheetFileName", () => {
  it("uses the room code and an ASCII slug of the title", () => {
    expect(sheetFileName(sampleRoom, "pdf")).toBe(
      "soal-K7M4QX-penilaian-harian-2-bilangan-bulat-dan-pecahan.pdf",
    );
    expect(sheetFileName({ code: "AB7XY2", title: "Ülangan: “Énergi”!" }, "docx")).toBe(
      "soal-AB7XY2-ulangan-energi.docx",
    );
    expect(sheetFileName({ code: "AB7XY2", title: "数学" }, "pdf")).toBe("soal-AB7XY2.pdf");
  });
});

describe("cleanText", () => {
  it("normalises line endings, tabs, and invisible marks", () => {
    expect(cleanText("  a\r\nb\tc​ ")).toBe("a\nb c");
    expect(cleanText(null)).toBe("");
  });
});

describe("PDF font coverage (FR-113)", () => {
  it("draws Indonesian text and common maths with the main font", () => {
    expect(pdfCanDraw("Suhu −4 °C naik 11 °C; x² + √16 ≤ π ≈ 3,14 dan ½ × 2 ÷ 4 ≠ 0…")).toBe(true);
    expect(fontSlot("é".codePointAt(0) ?? 0)).toBe("primary");
    expect(fontSlot("α".codePointAt(0) ?? 0)).toBe("primary");
  });

  it("switches geometry and set symbols to the fallback font", () => {
    expect(pdfCanDraw("∠ABC ∈ △ ∥ ⊥ ∪ ⊂")).toBe(true);
    expect(splitRuns("∠ABC = 90°")).toEqual([
      { text: "∠", font: "fallback" },
      { text: "ABC = 90°", font: "primary" },
    ]);
  });

  it("cannot draw right-to-left scripts, CJK, or emoji", () => {
    expect(pdfCanDraw("بِسْمِ")).toBe(false);
    expect(pdfCanDraw("数学")).toBe(false);
    expect(pdfCanDraw("Bagus 👍")).toBe(false);
  });

  it("reports where the unsupported text is", () => {
    const questions = sampleQuestions(4, [{}, { body: "Arti kata كتاب adalah …" }, {}, {}]);
    const fourth = questions[3]?.options[1];
    if (!fourth) throw new Error("fixture");
    fourth.body = "数学";
    const block = pdfBlock(buildSheetModel(input({ questions })));
    expect(block).toEqual({ questions: [2, 4], header: false });
    expect(pdfBlockPlace({ questions: [2, 4], header: false })).toBe("soal nomor 2, 4");
    expect(pdfBlockPlace({ questions: [2], header: true })).toBe("soal nomor 2 dan judul atau kop");

    expect(pdfBlock(buildSheetModel(input()))).toBeNull();
    expect(
      pdfBlock(buildSheetModel(input({ room: { ...sampleRoom, title: "Ulangan 数学" } }))),
    ).toEqual({ questions: [], header: true });
  });
});
