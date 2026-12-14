import { splitRuns } from "./fonts";
import { fitPoints, type SheetImages } from "./images";
import {
  keyTableRows,
  pageLabel,
  SHEET_TEXT,
  type SheetModel,
  type SheetOption,
  type SheetQuestion,
} from "./model";

/**
 * pdfmake document definition for the question sheet (S21, docs/TRD.md
 * 6.17). Pure: no pdfmake import here, so it is cheap to test and the
 * library stays in the lazily loaded renderer (`pdf-render.ts`).
 */

export type PdfNode = Record<string, unknown>;
export type PdfContent = string | PdfNode | PdfContent[];

export interface PdfDefinition {
  pageSize: "A4";
  pageMargins: [number, number, number, number];
  info: { title: string };
  defaultStyle: PdfNode;
  content: PdfContent[];
  footer: (page: number, pages: number) => PdfNode;
}

export const PDF_FONT = "Tinos";
export const PDF_FALLBACK_FONT = "DejaVuSans";

/** A4 in points, with the approved 64 px (48 pt) margins. */
const PAGE_WIDTH = 595.28;
const MARGIN = 48;
const FOOTER_SPACE = 60;
const CONTENT_WIDTH = PAGE_WIDTH - 2 * MARGIN;
const COLUMN_GAP = 24;
const NUMBER_WIDTH = 20;
const NUMBER_GAP = 6;
const LETTER_WIDTH = 14;
const LOGO_SIZE = 57;
const LOGO_GAP = 12;
const KEY_NUMBER_WIDTH = 36;

const rule = (width: number): PdfNode => ({
  canvas: [
    { type: "line", x1: 0, y1: 0, x2: width, y2: 0, lineWidth: 2.25 },
    { type: "line", x1: 0, y1: 3.5, x2: width, y2: 3.5, lineWidth: 0.75 },
  ],
});

const dotted = (width: number): PdfNode => ({
  canvas: [
    {
      type: "line",
      x1: 0,
      y1: 11,
      x2: Math.max(width, 10),
      y2: 11,
      lineWidth: 0.75,
      dash: { length: 1, space: 2 },
    },
  ],
});

export function buildPdfDefinition(
  model: SheetModel,
  images: SheetImages,
): { definition: PdfDefinition; usesFallbackFont: boolean } {
  let usesFallbackFont = false;

  /** Text node whose symbols outside Tinos are switched to the fallback font. */
  const text = (value: string, style: PdfNode = {}): PdfNode => {
    const runs = splitRuns(value);
    if (runs.every((run) => run.font === "primary")) return { text: value, ...style };
    usesFallbackFont = true;
    return {
      text: runs.map((run) =>
        run.font === "fallback" ? { text: run.text, font: PDF_FALLBACK_FONT } : run.text,
      ),
      ...style,
    };
  };

  const bodyWidth =
    (model.columns === 2 ? (CONTENT_WIDTH - COLUMN_GAP) / 2 : CONTENT_WIDTH) -
    NUMBER_WIDTH -
    NUMBER_GAP;
  const photoMaxHeight = model.columns === 2 ? 170 : 220;

  const photo = (url: string | null, maxWidth: number, maxHeight: number): PdfNode | null => {
    const image = url ? images.get(url) : undefined;
    if (!image) return null;
    return { image: image.dataUrl, ...fitPoints(image, maxWidth, maxHeight), margin: [0, 4, 0, 2] };
  };

  const optionBody = (option: SheetOption, maxWidth: number): PdfContent[] => {
    const parts: PdfContent[] = [];
    if (option.body) parts.push(text(option.body));
    const image = photo(option.imageUrl, maxWidth, 110);
    if (image) parts.push(image);
    return parts.length > 0 ? parts : [""];
  };

  const options = (question: SheetQuestion): PdfNode => {
    if (question.layout === "inline") {
      return {
        margin: [0, 4, 0, 0],
        columnGap: 4,
        columns: question.options.map((option) =>
          text(`${option.letter}. ${option.body}`, { width: "*" }),
        ),
      };
    }
    return {
      margin: [0, 4, 0, 0],
      stack: question.options.map((option) => ({
        columnGap: 4,
        columns: [
          { width: LETTER_WIDTH, text: `${option.letter}.` },
          { width: "*", stack: optionBody(option, bodyWidth - LETTER_WIDTH - 4) },
        ],
      })),
    };
  };

  // A question never splits across pages or columns (FR-110). The outer
  // plain stack is what pdfmake's snaking columns can move as one block.
  const question = (q: SheetQuestion): PdfNode => {
    const body: PdfContent[] = [text(q.body)];
    const image = photo(q.imageUrl, bodyWidth, photoMaxHeight);
    if (image) body.push(image);
    if (q.options.length > 0) body.push(options(q));
    return {
      unbreakable: true,
      margin: [0, 0, 0, 12],
      stack: [
        {
          columnGap: NUMBER_GAP,
          columns: [
            { width: NUMBER_WIDTH, text: `${q.number}.`, alignment: "right" },
            { width: "*", stack: body },
          ],
        },
      ],
    };
  };

  const schoolLines: PdfContent[] = [
    text(model.school.name.toUpperCase(), { bold: true, fontSize: 16.5, characterSpacing: 0.4 }),
  ];
  if (model.school.contactLine)
    schoolLines.push(text(model.school.contactLine, { fontSize: 10.5 }));
  if (model.school.npsnLine) schoolLines.push(text(model.school.npsnLine, { fontSize: 10.5 }));

  const logo = model.school.logoUrl ? images.get(model.school.logoUrl) : undefined;
  const letterhead: PdfNode = logo
    ? {
        columnGap: LOGO_GAP,
        columns: [
          { width: LOGO_SIZE, image: logo.dataUrl, fit: [LOGO_SIZE, LOGO_SIZE] },
          {
            width: "*",
            alignment: "center",
            // Balance the logo so the text stays centred on the page.
            margin: [0, 2, LOGO_SIZE + LOGO_GAP, 0],
            stack: schoolLines,
          },
        ],
      }
    : { alignment: "center", stack: schoolLines };

  const metaRow = (label: string, value: PdfContent): PdfContent[] => [
    { text: label, noWrap: true },
    ":",
    value,
  ];
  const metaTable = (rows: PdfContent[][]): PdfNode => ({
    width: "*",
    layout: "noBorders",
    table: { widths: ["auto", "auto", "*"], body: rows },
  });
  const halfWidth = (CONTENT_WIDTH - COLUMN_GAP) / 2;

  const content: PdfContent[] = [
    letterhead,
    { margin: [0, 8, 0, 0], ...rule(CONTENT_WIDTH) },
    text(model.title.toUpperCase(), {
      bold: true,
      fontSize: 13.5,
      alignment: "center",
      margin: [0, 10, 0, 8],
    }),
    {
      columnGap: COLUMN_GAP,
      columns: [
        metaTable([
          metaRow(SHEET_TEXT.subject, text(model.subject)),
          metaRow(SHEET_TEXT.teacher, text(model.teacher)),
          metaRow(SHEET_TEXT.date, dotted(halfWidth - 110)),
        ]),
        metaTable([
          metaRow(SHEET_TEXT.questionCount, model.questionCountLabel),
          metaRow(SHEET_TEXT.duration, model.durationLabel),
        ]),
      ],
    },
    {
      margin: [0, 8, 0, 0],
      table: {
        widths: ["auto", "auto", "*", "auto", "auto", 110],
        body: [
          [
            SHEET_TEXT.studentName,
            ":",
            dotted(CONTENT_WIDTH - 280),
            SHEET_TEXT.studentClass,
            ":",
            dotted(110),
          ],
        ],
      },
      layout: {
        hLineWidth: () => 0.75,
        vLineWidth: (i: number, node: { table: { widths: unknown[] } }) =>
          i === 0 || i === node.table.widths.length ? 0.75 : 0,
        paddingTop: () => 5,
        paddingBottom: () => 5,
      },
    },
    { text: model.instruction, italics: true, margin: [0, 8, 0, 12] },
  ];

  const questions = model.questions.map(question);
  content.push(
    model.columns === 2
      ? {
          snakingColumns: true,
          columnGap: COLUMN_GAP,
          columns: [
            { width: "*", stack: questions },
            { width: "*", text: "" },
          ],
        }
      : { stack: questions },
  );

  if (model.key) {
    const header = [0, 1, 2, 3].flatMap(() => [
      { text: SHEET_TEXT.keyNumber, bold: true, alignment: "center" },
      { text: SHEET_TEXT.keyAnswer, bold: true, alignment: "center" },
    ]);
    const rows = keyTableRows(model.key).map((row) =>
      row.flatMap((entry) => [
        { text: entry ? String(entry.number) : "", alignment: "center" },
        {
          text: entry ? (entry.letter ?? SHEET_TEXT.noKey) : "",
          bold: true,
          alignment: "center",
        },
      ]),
    );
    content.push(
      {
        pageBreak: "before",
        columns: [
          text(model.school.name.toUpperCase(), { width: "*", bold: true, margin: [0, 3, 0, 0] }),
          {
            width: "auto",
            table: { body: [[{ text: SHEET_TEXT.teacherOnly, bold: true, fontSize: 10.5 }]] },
          },
        ],
      },
      { margin: [0, 8, 0, 0], ...rule(CONTENT_WIDTH) },
      {
        text: SHEET_TEXT.keyTitle,
        bold: true,
        fontSize: 15,
        alignment: "center",
        characterSpacing: 0.8,
        margin: [0, 14, 0, 2],
      },
      text(model.title, { bold: true, alignment: "center" }),
      text(`${model.subject} · ${model.questionCountLabel}`, {
        alignment: "center",
        margin: [0, 0, 0, 16],
      }),
      {
        table: {
          headerRows: 1,
          widths: [0, 1, 2, 3].flatMap(() => [KEY_NUMBER_WIDTH, "*"]),
          body: [header, ...rows],
        },
      },
      {
        text: [{ text: `${SHEET_TEXT.scoringLabel} `, bold: true }, model.scoringNote],
        margin: [0, 14, 0, 4],
      },
      { text: SHEET_TEXT.keyWarning, italics: true },
    );
  }

  const hasKey = model.key !== null;
  const footer = (page: number, pages: number): PdfNode => ({
    margin: [MARGIN, 14, MARGIN, 0],
    stack: [
      {
        canvas: [{ type: "line", x1: 0, y1: 0, x2: CONTENT_WIDTH, y2: 0, lineWidth: 0.75 }],
      },
      {
        margin: [0, 4, 0, 0],
        fontSize: 10,
        columnGap: 12,
        columns: [
          text(hasKey && page === pages ? model.keyFooter : model.footer, { width: "*" }),
          { width: "auto", text: pageLabel(page, pages) },
        ],
      },
    ],
  });

  return {
    definition: {
      pageSize: "A4",
      pageMargins: [MARGIN, MARGIN, MARGIN, FOOTER_SPACE],
      info: { title: model.title },
      defaultStyle: { font: PDF_FONT, fontSize: 12, lineHeight: 1.15 },
      content,
      footer,
    },
    usesFallbackFont,
  };
}
