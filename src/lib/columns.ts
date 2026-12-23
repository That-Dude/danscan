import type { ColumnId } from "./devices";

export interface Column {
  id: ColumnId;
  label: string;
  width: number;
  left?: boolean;
}

export const COLUMNS: Column[] = [
  { id: "ip", label: "IPv4 address", width: 132 },
  { id: "mac", label: "MAC address", width: 138 },
  { id: "ipv6", label: "IPv6 address", width: 190, left: true },
  { id: "hostname", label: "Hostname", width: 288 },
  { id: "ping", label: "Ping", width: 48 },
  { id: "vendor", label: "Vendor", width: 276, left: true },
  { id: "model", label: "Identification", width: 203, left: true },
  { id: "dnsName", label: "DNS Name", width: 150 },
  { id: "mdnsName", label: "mDNS Name", width: 150 },
  { id: "smbName", label: "SMB Name", width: 128 },
  { id: "smbDomain", label: "SMB Domain", width: 128 },
  { id: "ports", label: "TCP Ports", width: 160, left: true },
];

export const MIN_WIDTH = 36;

/** What the user changed. Unlisted columns are shown at their default width. */
export interface ColumnPrefs {
  hidden: ColumnId[];
  widths: Partial<Record<ColumnId, number>>;
}

export const DEFAULT_COLUMN_PREFS: ColumnPrefs = { hidden: [], widths: {} };

export const visibleColumns = (prefs: ColumnPrefs): Column[] =>
  COLUMNS.filter((c) => !prefs.hidden.includes(c.id)).map((c) => ({ ...c, width: prefs.widths[c.id] ?? c.width }));

export const withWidth = (prefs: ColumnPrefs, id: ColumnId, width: number): ColumnPrefs => ({
  ...prefs,
  widths: { ...prefs.widths, [id]: Math.max(MIN_WIDTH, Math.round(width)) },
});

/** Shows or hides a column. The last visible one stays, or there'd be no header to click. */
export function toggleColumn(prefs: ColumnPrefs, id: ColumnId): ColumnPrefs {
  if (prefs.hidden.includes(id)) return { ...prefs, hidden: prefs.hidden.filter((h) => h !== id) };
  return visibleColumns(prefs).length > 1 ? { ...prefs, hidden: [...prefs.hidden, id] } : prefs;
}
