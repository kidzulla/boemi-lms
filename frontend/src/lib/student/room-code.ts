/** Alfabet Room ID (FR-08): 31 simbol tanpa O/0/I/1/L. */
export const ROOM_CODE_ALPHABET = "ABCDEFGHJKMNPQRSTUVWXYZ23456789";
export const ROOM_CODE_LENGTH = 6;

/** Huruf besar + tanpa spasi; server juga tidak peka huruf besar. */
export function normalizeRoomCode(input: string): string {
  return input.trim().toUpperCase();
}

/** Bentuk valid: tepat 6 simbol dari alfabet. Tidak memeriksa keberadaan room. */
export function isRoomCodeShape(input: string): boolean {
  const code = normalizeRoomCode(input);
  return code.length === ROOM_CODE_LENGTH && [...code].every((c) => ROOM_CODE_ALPHABET.includes(c));
}
