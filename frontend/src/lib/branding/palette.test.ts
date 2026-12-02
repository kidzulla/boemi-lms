import {
  buildPalette,
  contrastRatioWithWhite,
  hexToHsv,
  hsvToHex,
  isHexColor,
  normalizeHex,
  passesAA,
  PALETTE_STEPS,
  PRESET_COLORS,
} from "./palette";

describe("buildPalette", () => {
  it("keeps the school colour exactly at step 600", () => {
    expect(buildPalette("#1F5C4A")["600"]).toBe("#1f5c4a");
    expect(buildPalette("#b42318")["600"]).toBe("#b42318");
  });

  it("produces ten valid hex steps that get lighter from 900 to 50", () => {
    const palette = buildPalette("#1f5c4a");
    for (const step of PALETTE_STEPS) expect(palette[step]).toMatch(/^#[0-9a-f]{6}$/);
    const ratios = PALETTE_STEPS.map((s) => contrastRatioWithWhite(palette[s]));
    for (let i = 1; i < ratios.length; i++) expect(ratios[i]).toBeGreaterThan(ratios[i - 1]);
    expect(contrastRatioWithWhite(palette["50"])).toBeLessThan(1.3);
    expect(contrastRatioWithWhite(palette["900"])).toBeGreaterThan(12);
  });

  it("works for every preset colour", () => {
    for (const preset of PRESET_COLORS) {
      expect(buildPalette(preset.hex)["600"]).toBe(preset.hex);
      expect(passesAA(preset.hex)).toBe(true);
    }
  });
});

describe("contrastRatioWithWhite", () => {
  it("is 1 for white and 21 for black", () => {
    expect(contrastRatioWithWhite("#ffffff")).toBeCloseTo(1, 5);
    expect(contrastRatioWithWhite("#000000")).toBeCloseTo(21, 5);
  });

  it("passesAA accepts dark green and rejects gold", () => {
    expect(passesAA("#1f5c4a")).toBe(true);
    expect(passesAA("#ffd700")).toBe(false);
  });
});

describe("hex helpers", () => {
  it("validates and normalises hex strings", () => {
    expect(isHexColor("#1F5C4A")).toBe(true);
    expect(isHexColor("1f5c4a")).toBe(true);
    expect(isHexColor("#abc")).toBe(true);
    expect(isHexColor("#12345")).toBe(false);
    expect(isHexColor("merah")).toBe(false);
    expect(normalizeHex(" #1F5C4A ")).toBe("#1f5c4a");
    expect(normalizeHex("#abc")).toBe("#aabbcc");
    expect(normalizeHex("xyz")).toBeNull();
  });

  it("round-trips hex through HSV", () => {
    for (const hex of ["#1f5c4a", "#ff0000", "#000000", "#ffffff", "#5e3bb0"]) {
      expect(hsvToHex(hexToHsv(hex))).toBe(hex);
    }
  });
});

// Hasil culori 4 sebelum diganti konversi sendiri (S9); harus tetap sama.
const CULORI_REFERENCE: Record<string, Record<string, string>> = {
  "#1f5c4a": {
    "50": "#edf8f4",
    "100": "#dceae5",
    "200": "#c2d6ce",
    "300": "#a1bcb1",
    "400": "#779c8e",
    "500": "#4b7a6a",
    "600": "#1f5c4a",
    "700": "#15493a",
    "800": "#0b372b",
    "900": "#04281e",
  },
  "#ff0000": {
    "50": "#fff2ef",
    "100": "#ffe5e1",
    "200": "#ffd2ca",
    "300": "#ffb7ac",
    "400": "#ff9384",
    "500": "#ff6352",
    "600": "#ff0000",
    "700": "#bb0000",
    "800": "#7b0000",
    "900": "#470000",
  },
  "#ffcc00": {
    "50": "#fdf5de",
    "100": "#fdf2d2",
    "200": "#feedc0",
    "300": "#fee7a7",
    "400": "#fedf85",
    "500": "#ffd559",
    "600": "#ffcc00",
    "700": "#af8b00",
    "800": "#654f00",
    "900": "#2b2000",
  },
  "#00e5ff": {
    "50": "#e2faff",
    "100": "#d7f9ff",
    "200": "#c7f7ff",
    "300": "#aff3ff",
    "400": "#8fefff",
    "500": "#62eaff",
    "600": "#00e5ff",
    "700": "#009daf",
    "800": "#005b66",
    "900": "#00272d",
  },
};

describe("buildPalette sama dengan culori", () => {
  it.each(Object.entries(CULORI_REFERENCE))("%s", (hex, expected) => {
    expect(buildPalette(hex)).toEqual(expected);
  });
});
