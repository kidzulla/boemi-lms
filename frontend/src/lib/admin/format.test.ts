import { academicYears, firstName, formatLastLogin, suggestUsername } from "./format";

describe("academicYears", () => {
  it("starts the school year in July", () => {
    expect(academicYears(new Date(2026, 5, 30))).toEqual({
      current: "2025/2026",
      next: "2026/2027",
    });
    expect(academicYears(new Date(2026, 6, 1))).toEqual({
      current: "2026/2027",
      next: "2027/2028",
    });
    expect(academicYears(new Date(2026, 10, 17))).toEqual({
      current: "2026/2027",
      next: "2027/2028",
    });
  });
});

describe("suggestUsername", () => {
  it("lowercases, drops titles after a comma and joins with dots", () => {
    expect(suggestUsername("Budi Santoso, S.Pd.")).toBe("budi.santoso");
    expect(suggestUsername("  Adinda   Putri ")).toBe("adinda.putri");
    expect(suggestUsername("Dra. Siti Aminah")).toBe("dra.siti.aminah");
    expect(suggestUsername("")).toBe("");
  });
});

describe("firstName", () => {
  it("returns the first word", () => {
    expect(firstName("Budi Santoso")).toBe("Budi");
  });
});

describe("formatLastLogin", () => {
  it("formats local date and time like the design (21 Nov 2026, 07.41)", () => {
    const local = new Date(2026, 10, 21, 7, 41);
    expect(formatLastLogin(local.toISOString())).toBe("21 Nov 2026, 07.41");
  });

  it("falls back to 'Belum pernah login'", () => {
    expect(formatLastLogin(null)).toBe("Belum pernah login");
    expect(formatLastLogin(undefined)).toBe("Belum pernah login");
    expect(formatLastLogin("bukan tanggal")).toBe("Belum pernah login");
  });
});
