import { afterLoginTarget, homeForRole } from "./redirect";

describe("afterLoginTarget", () => {
  it("maps each role to its home", () => {
    expect(homeForRole("super_admin")).toBe("/admin");
    expect(homeForRole("teacher")).toBe("/guru/room");
    expect(homeForRole("student")).toBe("/siswa");
    expect(homeForRole("proctor")).toBe("/pengawas");
  });

  it("honours an internal ?next= and ignores external ones", () => {
    expect(afterLoginTarget("student", "/r/ABC123")).toBe("/r/ABC123");
    expect(afterLoginTarget("student", undefined)).toBe("/siswa");
    expect(afterLoginTarget("student", "https://evil.example")).toBe("/siswa");
    expect(afterLoginTarget("student", "//evil.example")).toBe("/siswa");
  });
});
