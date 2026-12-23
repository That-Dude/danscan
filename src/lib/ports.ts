export type PortMode = "common" | "all" | "custom";

/** Reads "22, 80, 8000-8100". Returns `null` if it is empty or malformed. */
export function parsePorts(text: string): [number, number][] | null {
  const parts = text.split(/[,;]|(?<![\s-])\s+(?![\s-])/).map((p) => p.trim()).filter(Boolean);
  const ranges: [number, number][] = [];
  for (const part of parts) {
    const match = /^(\d{1,5})(?:\s*[-–]\s*(\d{1,5}))?$/.exec(part);
    if (!match) return null;
    const from = Number(match[1]);
    const to = Number(match[2] ?? match[1]);
    if (from < 1 || to > 65535 || from > to) return null;
    ranges.push([from, to]);
  }
  return ranges.length ? ranges : null;
}
