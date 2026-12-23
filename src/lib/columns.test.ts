import { expect, it } from "vitest";
import { COLUMNS, DEFAULT_COLUMN_PREFS, MIN_WIDTH, toggleColumn, visibleColumns, withWidth } from "./columns";

it("hides, restores and resizes columns", () => {
  const hidden = toggleColumn(DEFAULT_COLUMN_PREFS, "ipv6");
  expect(visibleColumns(hidden)).toHaveLength(COLUMNS.length - 1);
  expect(toggleColumn(hidden, "ipv6")).toEqual(DEFAULT_COLUMN_PREFS);
  expect(visibleColumns(withWidth(hidden, "ip", 200.4))[0].width).toBe(200);
  expect(withWidth(hidden, "ip", 1).widths.ip).toBe(MIN_WIDTH);
});

it("never hides the last column", () => {
  const all = COLUMNS.reduce((prefs, c) => toggleColumn(prefs, c.id), DEFAULT_COLUMN_PREFS);
  expect(visibleColumns(all)).toHaveLength(1);
});
