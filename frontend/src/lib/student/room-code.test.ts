import { isRoomCodeShape, normalizeRoomCode } from "./room-code";

describe("room-code", () => {
  it("normalizes case and whitespace", () => {
    expect(normalizeRoomCode("  ab7xy2 ")).toBe("AB7XY2");
  });

  it("accepts six symbols from the alphabet only", () => {
    expect(isRoomCodeShape("ab7xy2")).toBe(true);
    expect(isRoomCodeShape("AB7XY")).toBe(false);
    expect(isRoomCodeShape("AB7XY22")).toBe(false);
    expect(isRoomCodeShape("AB0XY2")).toBe(false); // 0 tidak ada di alfabet
    expect(isRoomCodeShape("ABIXY2")).toBe(false); // I tidak ada di alfabet
  });
});
