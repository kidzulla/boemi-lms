import { readFile } from "node:fs/promises";
import path from "node:path";

import { Packer } from "docx";
import JSZip from "jszip";
import { describe, expect, it } from "vitest";

import { buildDocx } from "./docx";
import { sampleImage, sampleLetterhead, sampleQuestions, sampleRoom } from "./fixtures";
import type { SheetImages } from "./images";
import { buildSheetModel, type ExportOptions, type SheetModel } from "./model";
import { buildPdfDefinition, PDF_FALLBACK_FONT } from "./pdf";
import { createSheetPdf, type FontLoader } from "./pdf-render";

const FONT_DIRS: Record<string, string> = {
  "Tinos-Regular.ttf": "tinos",
  "Tinos-Bold.ttf": "tinos",
  "Tinos-Italic.ttf": "tinos",
  "DejaVuSans.ttf": "dejavu",
};

/** Reads the same font files the browser would fetch. */
const fontFromDisk: FontLoader = async (file) =>
  new Uint8Array(
    await readFile(path.resolve("src/assets/fonts", FONT_DIRS[file.name] ?? "", file.name)),
  );

function sheet(
  options: ExportOptions,
  count = 20,
  extra: Parameters<typeof sampleQuestions>[1] = [],
): { model: SheetModel; images: SheetImages } {
  const questions = sampleQuestions(count, [{}, {}, { imageUrl: "/i/chart" }, ...extra]);
  const model = buildSheetModel({
    room: sampleRoom,
    questions,
    letterhead: { ...sampleLetterhead, logo_url: "/logo" },
    teacherName: "Rina Kartika, S.Pd.",
    options,
  });
  const images: SheetImages = new Map([
    ["/logo", sampleImage(256, 256)],
    ["/i/chart", sampleImage(320, 130)],
  ]);
  return { model, images };
}

const pageCount = (pdf: Uint8Array) =>
  (
    Buffer.from(pdf)
      .toString("latin1")
      .match(/\/Type \/Page\b(?!s)/g) ?? []
  ).length;

describe("buildPdfDefinition", () => {
  it("lays every question out once, in one column by default", () => {
    const { model, images } = sheet({ columns: 1, withKey: true });
    const { definition, usesFallbackFont } = buildPdfDefinition(model, images);
    const json = JSON.stringify(definition.content);
    expect(json).not.toContain("snakingColumns");
    for (let n = 1; n <= 20; n += 1) expect(json).toContain(`"text":"${n}."`);
    expect(json.match(/"unbreakable":true/g)).toHaveLength(20);
    expect(json).toContain("data:image/png;base64,");
    expect(usesFallbackFont).toBe(false);
  });

  it("flows questions through two columns when asked", () => {
    const { model, images } = sheet({ columns: 2, withKey: true });
    const json = JSON.stringify(buildPdfDefinition(model, images).definition.content);
    expect(json).toContain('"snakingColumns":true');
  });

  it("prints the key only when it is included", () => {
    const withKey = sheet({ columns: 1, withKey: true });
    const withoutKey = sheet({ columns: 1, withKey: false });
    const a = JSON.stringify(buildPdfDefinition(withKey.model, withKey.images).definition.content);
    const b = JSON.stringify(
      buildPdfDefinition(withoutKey.model, withoutKey.images).definition.content,
    );
    expect(a).toContain("KUNCI JAWABAN");
    expect(a).toContain("DOKUMEN GURU");
    expect(b).not.toContain("KUNCI JAWABAN");
    expect(b).not.toContain("DOKUMEN GURU");
    expect(b).not.toContain("Pedoman penilaian");
  });

  it("labels the last page as the key page in the footer", () => {
    const { model, images } = sheet({ columns: 1, withKey: true });
    const { definition } = buildPdfDefinition(model, images);
    expect(JSON.stringify(definition.footer(1, 3))).toContain("Halaman 1 dari 3");
    expect(JSON.stringify(definition.footer(1, 3))).not.toContain("Kunci jawaban");
    expect(JSON.stringify(definition.footer(3, 3))).toContain("Kunci jawaban");

    const plain = sheet({ columns: 1, withKey: false });
    const footer = buildPdfDefinition(plain.model, plain.images).definition.footer(3, 3);
    expect(JSON.stringify(footer)).not.toContain("Kunci jawaban");
  });

  it("switches symbols outside the main font to the fallback font", () => {
    const { model, images } = sheet({ columns: 1, withKey: false }, 4, [
      { body: "Besar ∠ABC pada △ABC adalah …" },
    ]);
    const { definition, usesFallbackFont } = buildPdfDefinition(model, images);
    expect(usesFallbackFont).toBe(true);
    expect(JSON.stringify(definition.content)).toContain(
      `{"text":"∠","font":"${PDF_FALLBACK_FONT}"}`,
    );
  });
});

describe("createSheetPdf", () => {
  it("renders a real PDF whose key sits on one extra page", async () => {
    const withKey = sheet({ columns: 1, withKey: true });
    const withoutKey = sheet({ columns: 1, withKey: false });
    const a = await (await createSheetPdf(withKey.model, withKey.images, fontFromDisk)).getBuffer();
    const b = await (
      await createSheetPdf(withoutKey.model, withoutKey.images, fontFromDisk)
    ).getBuffer();
    expect(Buffer.from(a.subarray(0, 5)).toString("latin1")).toBe("%PDF-");
    expect(pageCount(b)).toBeGreaterThanOrEqual(2);
    expect(pageCount(a)).toBe(pageCount(b) + 1);
  }, 30_000);

  it("needs no more pages in two columns, and embeds the fallback font on demand", async () => {
    const one = sheet({ columns: 1, withKey: false });
    const two = sheet({ columns: 2, withKey: false }, 20, [
      { body: "Besar ∠ABC pada △ABC adalah …" },
    ]);
    const a = await (await createSheetPdf(one.model, one.images, fontFromDisk)).getBuffer();
    const b = await (await createSheetPdf(two.model, two.images, fontFromDisk)).getBuffer();
    expect(pageCount(b)).toBeLessThanOrEqual(pageCount(a));
    expect(Buffer.from(b).toString("latin1")).toContain("DejaVuSans");
    expect(Buffer.from(a).toString("latin1")).not.toContain("DejaVuSans");
  }, 30_000);
});

/**
 * Opt-in: writes sample files for a visual check against the approved
 * design. `EXPORT_SAMPLE_DIR=/some/dir pnpm vitest run src/lib/teacher/export`
 */
describe.runIf(process.env.EXPORT_SAMPLE_DIR)("sample files", () => {
  it("writes one PDF and one DOCX per layout", async () => {
    const { mkdir, writeFile } = await import("node:fs/promises");
    const dir = process.env.EXPORT_SAMPLE_DIR ?? "";
    await mkdir(dir, { recursive: true });
    const png = new Uint8Array(
      await readFile(path.resolve("../backend/seed/images/diagram-batang.png")),
    );
    const chart = {
      dataUrl: `data:image/png;base64,${Buffer.from(png).toString("base64")}`,
      bytes: png,
      type: "png" as const,
      width: 640,
      height: 400,
    };
    for (const columns of [1, 2] as const) {
      const { model, images } = sheet({ columns, withKey: true }, 20, [
        {},
        {},
        { body: "Besar ∠ABC pada △ABC di samping adalah … (π ≈ 3,14; x² ≤ √16)" },
      ]);
      images.set("/i/chart", chart);
      images.set("/logo", chart);
      const pdf = await (await createSheetPdf(model, images, fontFromDisk)).getBuffer();
      await writeFile(path.join(dir, `contoh-${columns}-kolom.pdf`), pdf);
      await writeFile(
        path.join(dir, `contoh-${columns}-kolom.docx`),
        await Packer.toBuffer(buildDocx(model, images)),
      );
    }
  }, 60_000);
});

describe("buildDocx", () => {
  async function unzip(options: ExportOptions) {
    const { model, images } = sheet(options);
    const zip = await JSZip.loadAsync(await Packer.toBuffer(buildDocx(model, images)));
    const read = async (name: string) => (await zip.file(name)?.async("string")) ?? "";
    const names = Object.keys(zip.files);
    return { zip, read, names, document: await read("word/document.xml") };
  }

  it("holds every question, the images, and a page-number footer", async () => {
    const { document, names, read } = await unzip({ columns: 1, withKey: true });
    expect(document).toContain("Hasil dari 18 − (−7) + (−12) adalah …");
    expect(document).toContain("PENILAIAN HARIAN 2: BILANGAN BULAT DAN PECAHAN");
    expect(document).toContain("SMP CONTOH NUSANTARA");
    expect(document).toContain("Rina Kartika, S.Pd.");
    expect(document.match(/<w:drawing>/g)).toHaveLength(2);
    // The fixture logo and chart share bytes, which docx stores once.
    expect(names.some((n) => n.startsWith("word/media/"))).toBe(true);
    expect(document).not.toContain('w:num="2"');

    const footers = await Promise.all(
      names.filter((n) => /^word\/footer\d+\.xml$/.test(n)).map(read),
    );
    expect(footers.length).toBeGreaterThanOrEqual(2);
    expect(footers.every((f) => f.includes("Halaman") && f.includes("NUMPAGES"))).toBe(true);
    expect(footers.some((f) => f.includes("Kunci jawaban"))).toBe(true);
  });

  it("uses a two-column section with a separator for the questions", async () => {
    const { document } = await unzip({ columns: 2, withKey: false });
    expect(document).toMatch(/<w:cols[^>]*w:num="2"/);
    expect(document).toMatch(/<w:cols[^>]*w:sep="(1|true)"/);
  });

  it("keeps the key out when it is not included", async () => {
    const withKey = await unzip({ columns: 1, withKey: true });
    const withoutKey = await unzip({ columns: 1, withKey: false });
    expect(withKey.document).toContain("KUNCI JAWABAN");
    expect(withoutKey.document).not.toContain("KUNCI JAWABAN");
    expect(withoutKey.document).not.toContain("DOKUMEN GURU");
    expect(withoutKey.document).not.toContain("Pedoman penilaian");
  });

  it("ties the parts of a question together so it never splits", async () => {
    const { document } = await unzip({ columns: 1, withKey: false });
    expect(document).toContain("<w:keepNext/>");
    expect(document).toContain("<w:keepLines/>");
  });
});
