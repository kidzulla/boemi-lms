// pdfmake 0.3 ships no type declarations; this covers only what the question
// sheet export uses (`src/lib/teacher/export/pdf-render.ts`).
declare module "pdfmake/build/pdfmake" {
  interface PdfOutputDocument {
    getBlob(): Promise<Blob>;
    getBuffer(): Promise<Uint8Array>;
  }

  interface PdfMake {
    createPdf(definition: object): PdfOutputDocument;
    addVirtualFileSystem(vfs: Record<string, string>): void;
    setFonts(fonts: Record<string, Record<string, string>>): void;
    setUrlAccessPolicy(policy: (url: string) => boolean): void;
  }

  const pdfMake: PdfMake;
  export default pdfMake;
}
