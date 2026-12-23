import type { ScannedDevice, ScanTarget } from "./api";

export interface OpenPort {
  port: number;
  service: string | null;
}

export interface Device extends ScannedDevice {
  lastSeen: number;
  /** Not found by the latest scan that covered its address. */
  offline: boolean;
  /** `null` until a port scan has run. */
  ports: OpenPort[] | null;
}

/** What the user wrote about a device. */
export interface Note {
  hostname?: string;
  comment?: string;
  /** Extra addresses for the Open in Browser menu; see lib/urls.ts. */
  urls?: string[];
}

export type Notes = Record<string, Note>;

export type ColumnId =
  | "ip"
  | "mac"
  | "ipv6"
  | "hostname"
  | "ping"
  | "vendor"
  | "model"
  | "dnsName"
  | "mdnsName"
  | "smbName"
  | "smbDomain"
  | "ports";

export interface Sort {
  column: ColumnId;
  descending: boolean;
}

export type Status = "online" | "silent" | "offline";

/** Notes follow the MAC address, since DHCP can move a device to another IP. */
export const noteKey = (device: ScannedDevice) => device.mac ?? device.ip;

export const hostname = (device: Device, notes: Notes) =>
  notes[noteKey(device)]?.hostname ||
  device.mdnsNames[0] ||
  device.dnsName ||
  device.smbName ||
  "";

export const status = (device: Device): Status =>
  device.offline ? "offline" : device.pingMs === null ? "silent" : "online";

export const STATUS_LABEL: Record<Status, string> = {
  online: "Responds to ping",
  silent: "In the ARP table, but does not respond to ping",
  offline: "Not found by the latest scan",
};

/** Whether software chose the MAC address, so that it says nothing about the maker. */
const isLocalMac = (mac: string) => (parseInt(mac.slice(0, 2), 16) & 0x02) !== 0;

export const vendorText = (device: ScannedDevice) =>
  device.vendor ?? (device.mac && isLocalMac(device.mac) ? "Locally administered" : "");

/** Empty until a port scan has run. */
export const portList = (device: Device) =>
  device.ports?.length === 0 ? "none open" : (device.ports?.map((p) => p.port).join(", ") ?? "");

/** Routable addresses first, link-local ones last. */
export const sortedIpv6 = (device: ScannedDevice) =>
  [...device.ipv6].sort((a, b) => Number(a.startsWith("fe80:")) - Number(b.startsWith("fe80:")) || a.localeCompare(b));

export function cellText(device: Device, column: ColumnId, notes: Notes): string {
  switch (column) {
    case "ip":
      return device.ip;
    case "mac":
      return device.mac ?? "";
    case "ipv6":
      return sortedIpv6(device).join(", ");
    case "hostname":
      return hostname(device, notes);
    case "ping":
      return STATUS_LABEL[status(device)];
    case "vendor":
      return vendorText(device);
    case "model":
      return device.model ?? "";
    case "dnsName":
      return device.dnsName ?? "";
    case "mdnsName":
      return device.mdnsNames[0] ?? "";
    case "smbName":
      return device.smbName ?? "";
    case "smbDomain":
      return device.smbDomain ?? "";
    case "ports":
      return portList(device);
  }
}

/** The numeric value of an IPv4 address, or `null` if it is malformed. */
export function parseIp(text: string): number | null {
  const parts = text.trim().split(".");
  if (parts.length !== 4 || !parts.every((p) => /^(0|[1-9]\d{0,2})$/.test(p) && Number(p) < 256)) {
    return null;
  }
  return parts.reduce((value, part) => value * 256 + Number(part), 0);
}

const ipValue = (ip: string) => parseIp(ip) ?? 0;

export const MAX_ADDRESSES = 65536;

/** A message for the user, or `null` if the range can be scanned. */
export function rangeError(from: string, to: string): string | null {
  const [a, b] = [parseIp(from), parseIp(to)];
  if (a === null || b === null) return "Enter two IPv4 addresses.";
  if (a > b) return "“From” must not be after “To”.";
  if (b - a >= MAX_ADDRESSES) return `Scan at most ${MAX_ADDRESSES.toLocaleString("en")} addresses.`;
  return null;
}

/** Applies a scan result. Facts an earlier scan found are kept if this one missed them. */
export function mergeDevice(known: Device | undefined, found: ScannedDevice, now: number): Device {
  const fresh: Device = { ...found, lastSeen: now, offline: false, ports: null };
  const replaced = known?.mac && found.mac && known.mac !== found.mac;
  if (!known || replaced) return fresh;
  return {
    ...fresh,
    mac: found.mac ?? known.mac,
    vendor: found.mac ? found.vendor : known.vendor,
    model: found.model ?? known.model,
    dnsName: found.dnsName ?? known.dnsName,
    smbName: found.smbName ?? known.smbName,
    smbDomain: found.smbName ? found.smbDomain : known.smbDomain,
    mdnsNames: found.mdnsNames.length ? found.mdnsNames : known.mdnsNames,
    ipv6: found.ipv6.length ? found.ipv6 : known.ipv6,
    ports: known.ports,
  };
}

/** Marks devices in the scanned range that the scan did not find. */
export function markOffline(devices: Device[], range: ScanTarget, startedAt: number): Device[] {
  const [from, to] = [ipValue(range.from), ipValue(range.to)];
  return devices.map((device) => {
    const ip = ipValue(device.ip);
    const missed = ip >= from && ip <= to && device.lastSeen < startedAt;
    return missed ? { ...device, offline: true } : device;
  });
}

const STATUS_ORDER: Status[] = ["online", "silent", "offline"];

export function visibleDevices(devices: Device[], notes: Notes, search: string, sort: Sort) {
  const needle = search.trim().toLowerCase();
  const matches = (device: Device) =>
    [
      device.ip,
      device.mac,
      ...device.ipv6,
      hostname(device, notes),
      vendorText(device),
      device.model,
      device.dnsName,
      ...device.mdnsNames,
      device.smbName,
      device.smbDomain,
      portList(device),
      notes[noteKey(device)]?.comment,
    ].some((text) => text?.toLowerCase().includes(needle));

  const byIp = (a: Device, b: Device) => ipValue(a.ip) - ipValue(b.ip);
  const direction = sort.descending ? -1 : 1;
  const compare = (a: Device, b: Device) => {
    if (sort.column === "ip") return direction * byIp(a, b);
    if (sort.column === "ping") {
      const order = STATUS_ORDER.indexOf(status(a)) - STATUS_ORDER.indexOf(status(b));
      return direction * order || byIp(a, b);
    }
    const [x, y] = [cellText(a, sort.column, notes), cellText(b, sort.column, notes)];
    // Blanks stay at the bottom in both directions.
    if (!x || !y) return Number(!x) - Number(!y) || byIp(a, b);
    return direction * x.localeCompare(y, undefined, { numeric: true }) || byIp(a, b);
  };
  return (needle ? devices.filter(matches) : [...devices]).sort(compare);
}

export function formatLastSeen(lastSeen: number, now: number): string {
  const minutes = Math.floor((now - lastSeen) / 60_000);
  if (minutes < 1) return "now";
  if (minutes < 60) return `${minutes} min ago`;
  return new Date(lastSeen).toLocaleString();
}
