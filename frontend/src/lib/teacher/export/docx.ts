import {
  AlignmentType,
  BorderStyle,
  Document,
  Footer,
  ImageRun,
  LeaderType,
  Packer,
  PageNumber,
  Paragraph,
  SectionType,
  Table,
  TableBorders,
  TableCell,
  TableLayoutType,
  TableRow,
  TabStopType,
  TextRun,
  VerticalAlign,
  WidthType,
  type IParagraphOptions,
  type IRunOptions,
  type ISectionOptions,
} from "docx";

import { fitPoints, type PreparedImage, type SheetImages } from "./images";
import {
  keyTableRows,
  KEY_PAIRS,
  PAGE_WORDS,
  SHEET_TEXT,
  type SheetModel,
  type SheetQuestion,
} from "./model";

/**
 * Word document for the question sheet (S21, docs/TRD.md 6.17). Reached
 * only through `import()`, so the `docx` library stays out of page bundles.
 * Lengths are twips (1/20 pt) and font sizes half-points, as Word stores
 * them. The font is named, not embedded: Word substitutes per script.
 */

const FONT = "Times New Roman";
const pt = (points: number) => Math.round(points * 20);

const PAGE = { width: 11906, height: 16838 };
const MARGIN = pt(48);
const PAGE_MARGIN = {
  top: MARGIN,
  right: MARGIN,
  bottom: pt(60),
  left: MARGIN,
  header: pt(24),
  footer: pt(28),
};
const CONTENT = PAGE.width - 2 * MARGIN;
const COLUMN_GAP = pt(24);
const NUMBER_INDENT = pt(22);
const LETTER_INDENT = pt(17);
const LOGO_PT = 57;
const LOGO_CELL = pt(LOGO_PT + 12);
const CELL_PAD = 115;

/** Paper ink: plain black, not a UI colour token. */
const INK = "000000";

const NO_BORDER = { style: BorderStyle.NONE, size: 0, color: "auto" } as const;
const LINE = { style: BorderStyle.SINGLE, size: 6, color: INK } as const;

/** Text with `\n` kept as line breaks inside one paragraph. */
function runs(text: string, style: Partial<IRunOptions> = {}): TextRun[] {
  return text
    .split("\n")
    .map(
      (line, index) => new TextRun({ ...style, text: line, ...(index > 0 ? { break: 1 } : {}) }),
    );
}

function picture(image: PreparedImage, maxWidthPt: number, maxHeightPt: number): ImageRun {
  const size = fitPoints(image, maxWidthPt, maxHeightPt);
  return new ImageRun({
    type: image.type,
    data: image.bytes,
    // docx wants pixels at 96 dpi.
    transformation: {
      width: Math.round(size.width / 0.75),
      height: Math.round(size.height / 0.75),
    },
  });
}

const doubleRule = () =>
  new Paragraph({
    spacing: { before: pt(6), after: 0, line: 60 },
    border: {
      top: { style: BorderStyle.THICK_THIN_SMALL_GAP, size: 24, color: INK, space: 1 },
    },
    children: [new TextRun({ text: "", size: 4 })],
  });

function plainCell(children: Paragraph[], width: number, extra: object = {}): TableCell {
  return new TableCell({
    width: { size: width, type: WidthType.DXA },
    verticalAlign: VerticalAlign.CENTER,
    children,
    ...extra,
  });
}

function letterhead(model: SheetModel, images: SheetImages): (Paragraph | Table)[] {
  const centered = (text: string, style: Partial<IRunOptions>) =>
    new Paragraph({
      alignment: AlignmentType.CENTER,
      spacing: { after: 0 },
      children: runs(text, style),
    });
  const lines = [centered(model.school.name.toUpperCase(), { bold: true, size: 33 })];
  if (model.school.contactLine) lines.push(centered(model.school.contactLine, { size: 21 }));
  if (model.school.npsnLine) lines.push(centered(model.school.npsnLine, { size: 21 }));

  const logo = model.school.logoUrl ? images.get(model.school.logoUrl) : undefined;
  if (!logo) return lines;
  // Logo left, an empty cell of the same width right, so the text is centred.
  return [
    new Table({
      width: { size: CONTENT, type: WidthType.DXA },
      columnWidths: [LOGO_CELL, CONTENT - 2 * LOGO_CELL, LOGO_CELL],
      layout: TableLayoutType.FIXED,
      borders: TableBorders.NONE,
      rows: [
        new TableRow({
          children: [
            plainCell([new Paragraph({ children: [picture(logo, LOGO_PT, LOGO_PT)] })], LOGO_CELL),
            plainCell(lines, CONTENT - 2 * LOGO_CELL),
            plainCell([new Paragraph({ children: [] })], LOGO_CELL),
          ],
        }),
      ],
    }),
  ];
}

function examDetails(model: SheetModel): Table {
  const half = CONTENT / 2;
  const widths = [pt(78), pt(10), half - pt(88), pt(66), pt(10), half - pt(76)];
  const cell = (text: string, index: number) =>
    plainCell([new Paragraph({ spacing: { after: 0 }, children: runs(text) })], widths[index] ?? 0);
  const dottedCell = (index: number) =>
    plainCell(
      [
        new Paragraph({
          spacing: { after: 0 },
          tabStops: [{ type: TabStopType.LEFT, position: pt(150), leader: LeaderType.DOT }],
          children: [new TextRun({ text: "\t" })],
        }),
      ],
      widths[index] ?? 0,
    );
  const row = (cells: TableCell[]) => new TableRow({ children: cells });
  return new Table({
    width: { size: CONTENT, type: WidthType.DXA },
    columnWidths: widths,
    layout: TableLayoutType.FIXED,
    borders: TableBorders.NONE,
    rows: [
      row([
        cell(SHEET_TEXT.subject, 0),
        cell(":", 1),
        cell(model.subject, 2),
        cell(SHEET_TEXT.questionCount, 3),
        cell(":", 4),
        cell(model.questionCountLabel, 5),
      ]),
      row([
        cell(SHEET_TEXT.teacher, 0),
        cell(":", 1),
        cell(model.teacher, 2),
        cell(SHEET_TEXT.duration, 3),
        cell(":", 4),
        cell(model.durationLabel, 5),
      ]),
      row([
        cell(SHEET_TEXT.date, 0),
        cell(":", 1),
        dottedCell(2),
        cell("", 3),
        cell("", 4),
        cell("", 5),
      ]),
    ],
  });
}

/** Bordered box with blank Nama and Kelas lines to fill in by hand. */
function identityBox(): Table {
  const inner = CONTENT - 2 * CELL_PAD;
  return new Table({
    width: { size: CONTENT, type: WidthType.DXA },
    columnWidths: [CONTENT],
    layout: TableLayoutType.FIXED,
    borders: {
      top: LINE,
      bottom: LINE,
      left: LINE,
      right: LINE,
      insideHorizontal: NO_BORDER,
      insideVertical: NO_BORDER,
    },
    rows: [
      new TableRow({
        children: [
          new TableCell({
            width: { size: CONTENT, type: WidthType.DXA },
            margins: { top: pt(5), bottom: pt(5), left: CELL_PAD, right: CELL_PAD },
            children: [
              new Paragraph({
                spacing: { after: 0 },
                tabStops: [
                  {
                    type: TabStopType.LEFT,
                    position: Math.round(inner * 0.62),
                    leader: LeaderType.DOT,
                  },
                  { type: TabStopType.RIGHT, position: inner, leader: LeaderType.DOT },
                ],
                children: [
                  new TextRun({ text: `${SHEET_TEXT.studentName} : ` }),
                  new TextRun({ text: "\t" }),
                  new TextRun({ text: `    ${SHEET_TEXT.studentClass} : ` }),
                  new TextRun({ text: "\t" }),
                ],
              }),
            ],
          }),
        ],
      }),
    ],
  });
}

function header(model: SheetModel, images: SheetImages): (Paragraph | Table)[] {
  return [
    ...letterhead(model, images),
    doubleRule(),
    new Paragraph({
      alignment: AlignmentType.CENTER,
      spacing: { before: pt(10), after: pt(8) },
      children: runs(model.title.toUpperCase(), { bold: true, size: 27 }),
    }),
    examDetails(model),
    new Paragraph({
      spacing: { after: 0, line: 120 },
      children: [new TextRun({ text: "", size: 8 })],
    }),
    identityBox(),
    new Paragraph({
      // In two columns the section break adds an empty line of its own.
      spacing: { before: pt(8), after: model.columns === 2 ? 0 : pt(12) },
      children: runs(model.instruction, { italics: true }),
    }),
  ];
}

/**
 * One question as a chain of paragraphs tied with "keep with next", so Word
 * moves the whole question to the next page or column (FR-110).
 */
function question(
  q: SheetQuestion,
  images: SheetImages,
  bodyWidthPt: number,
  photoMaxHeightPt: number,
): Paragraph[] {
  const blocks: IParagraphOptions[] = [
    {
      indent: { left: NUMBER_INDENT, hanging: NUMBER_INDENT },
      tabStops: [{ type: TabStopType.LEFT, position: NUMBER_INDENT }],
      spacing: { after: 0 },
      children: [new TextRun({ text: `${q.number}.\t` }), ...runs(q.body)],
    },
  ];

  const image = q.imageUrl ? images.get(q.imageUrl) : undefined;
  if (image) {
    blocks.push({
      indent: { left: NUMBER_INDENT },
      spacing: { before: pt(4), after: pt(2) },
      children: [picture(image, bodyWidthPt, photoMaxHeightPt)],
    });
  }

  if (q.layout === "inline") {
    const step = pt(bodyWidthPt) / q.options.length;
    blocks.push({
      indent: { left: NUMBER_INDENT },
      tabStops: q.options.slice(1).map((_, i) => ({
        type: TabStopType.LEFT,
        position: Math.round(NUMBER_INDENT + step * (i + 1)),
      })),
      spacing: { before: pt(4), after: 0 },
      children: q.options.flatMap((option, i) => [
        ...(i > 0 ? [new TextRun({ text: "\t" })] : []),
        new TextRun({ text: `${option.letter}. ${option.body}` }),
      ]),
    });
  } else {
    const left = NUMBER_INDENT + LETTER_INDENT;
    q.options.forEach((option, i) => {
      blocks.push({
        indent: { left, hanging: LETTER_INDENT },
        tabStops: [{ type: TabStopType.LEFT, position: left }],
        spacing: { before: i === 0 ? pt(4) : 0, after: 0 },
        children: [new TextRun({ text: `${option.letter}.\t` }), ...runs(option.body)],
      });
      const optionImage = option.imageUrl ? images.get(option.imageUrl) : undefined;
      if (optionImage) {
        blocks.push({
          indent: { left },
          spacing: { before: pt(2), after: pt(2) },
          children: [picture(optionImage, bodyWidthPt - 17, 110)],
        });
      }
    });
  }

  return blocks.map((block, index) => {
    const last = index === blocks.length - 1;
    return new Paragraph({
      ...block,
      keepLines: true,
      keepNext: !last,
      spacing: last ? { ...block.spacing, after: pt(12) } : block.spacing,
    });
  });
}

function keyPage(model: SheetModel): (Paragraph | Table)[] {
  const key = model.key ?? [];
  const numberWidth = pt(36);
  const answerWidth = Math.floor(CONTENT / KEY_PAIRS) - numberWidth;
  const widths = Array.from({ length: KEY_PAIRS }, () => [numberWidth, answerWidth]).flat();
  const cell = (text: string, index: number, bold: boolean) =>
    plainCell(
      [
        new Paragraph({
          alignment: AlignmentType.CENTER,
          spacing: { before: pt(2), after: pt(2) },
          children: [new TextRun({ text, bold })],
        }),
      ],
      widths[index] ?? 0,
    );
  const headerRow = new TableRow({
    tableHeader: true,
    children: widths.map((_, i) =>
      cell(i % 2 === 0 ? SHEET_TEXT.keyNumber : SHEET_TEXT.keyAnswer, i, true),
    ),
  });
  const rows = keyTableRows(key).map(
    (row) =>
      new TableRow({
        children: row.flatMap((entry, pair) => [
          cell(entry ? String(entry.number) : "", pair * 2, false),
          cell(entry ? (entry.letter ?? SHEET_TEXT.noKey) : "", pair * 2 + 1, true),
        ]),
      }),
  );
  const centered = (text: string, style: Partial<IRunOptions>, after = 0) =>
    new Paragraph({
      alignment: AlignmentType.CENTER,
      spacing: { after },
      children: runs(text, style),
    });

  return [
    new Paragraph({
      tabStops: [{ type: TabStopType.RIGHT, position: CONTENT }],
      spacing: { after: 0 },
      children: [
        ...runs(model.school.name.toUpperCase(), { bold: true }),
        new TextRun({ text: "\t" }),
        new TextRun({
          text: ` ${SHEET_TEXT.teacherOnly} `,
          bold: true,
          size: 21,
          border: { style: BorderStyle.SINGLE, size: 6, color: INK, space: 2 },
        }),
      ],
    }),
    doubleRule(),
    new Paragraph({
      alignment: AlignmentType.CENTER,
      spacing: { before: pt(14), after: pt(2) },
      children: [
        new TextRun({ text: SHEET_TEXT.keyTitle, bold: true, size: 30, characterSpacing: 16 }),
      ],
    }),
    centered(model.title, { bold: true }),
    centered(`${model.subject} · ${model.questionCountLabel}`, {}, pt(16)),
    new Table({
      width: { size: widths.reduce((sum, w) => sum + w, 0), type: WidthType.DXA },
      columnWidths: widths,
      layout: TableLayoutType.FIXED,
      rows: [headerRow, ...rows],
    }),
    new Paragraph({
      spacing: { before: pt(14), after: pt(4) },
      children: [
        new TextRun({ text: `${SHEET_TEXT.scoringLabel} `, bold: true }),
        new TextRun({ text: model.scoringNote }),
      ],
    }),
    new Paragraph({ children: runs(SHEET_TEXT.keyWarning, { italics: true }) }),
  ];
}

function footer(text: string): Footer {
  return new Footer({
    children: [
      new Paragraph({
        border: { top: { style: BorderStyle.SINGLE, size: 6, color: INK, space: 4 } },
        tabStops: [{ type: TabStopType.RIGHT, position: CONTENT }],
        children: [
          ...runs(text, { size: 20 }),
          new TextRun({ text: "\t", size: 20 }),
          new TextRun({
            size: 20,
            children: [
              `${PAGE_WORDS.page} `,
              PageNumber.CURRENT,
              ` ${PAGE_WORDS.of} `,
              PageNumber.TOTAL_PAGES,
            ],
          }),
        ],
      }),
    ],
  });
}

export function buildDocx(model: SheetModel, images: SheetImages): Document {
  const page = { size: PAGE, margin: PAGE_MARGIN };
  const contentPt = CONTENT / 20;
  const columnPt = model.columns === 2 ? (contentPt - COLUMN_GAP / 20) / 2 : contentPt;
  const bodyWidthPt = columnPt - NUMBER_INDENT / 20;
  const photoMaxHeightPt = model.columns === 2 ? 170 : 220;
  const questions = model.questions.flatMap((q) =>
    question(q, images, bodyWidthPt, photoMaxHeightPt),
  );
  const sheetFooter = { default: footer(model.footer) };

  const sections: ISectionOptions[] =
    model.columns === 2
      ? [
          { properties: { page }, footers: sheetFooter, children: header(model, images) },
          {
            properties: {
              page,
              type: SectionType.CONTINUOUS,
              column: { count: 2, space: COLUMN_GAP, separate: true, equalWidth: true },
            },
            footers: sheetFooter,
            children: questions,
          },
        ]
      : [
          {
            properties: { page },
            footers: sheetFooter,
            children: [...header(model, images), ...questions],
          },
        ];

  if (model.key) {
    sections.push({
      properties: { page, type: SectionType.NEXT_PAGE },
      footers: { default: footer(model.keyFooter) },
      children: keyPage(model),
    });
  }

  return new Document({
    title: model.title,
    styles: {
      default: {
        document: {
          run: { font: FONT, size: 24, color: INK },
          paragraph: { spacing: { line: 276 } },
        },
      },
    },
    sections,
  });
}

export async function renderDocx(model: SheetModel, images: SheetImages): Promise<Blob> {
  return Packer.toBlob(buildDocx(model, images));
}
