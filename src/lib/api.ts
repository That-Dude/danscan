// Typed wrappers around the Rust commands in src-tauri/src/lib.rs.
import { Channel, invoke } from "@tauri-apps/api/core";

export interface NetInterface {
  name: string;
  /** What to call it in the UI. */
  label: string;
  friendlyName: string | null;
  mac: string | null;
  ip: string;
  mask: string;
  gateway: string | null;
  isDefault: boolean;
  from: string;
  to: string;
}

export interface ScannedDevice {
  ip: string;
  ipv6: string[];
  mac: string | null;
  vendor: string | null;
  pingMs: number | null;
  model: string | null;
  dnsName: string | null;
  mdnsNames: string[];
  smbName: string | null;
  smbDomain: string | null;
}

export type ScanEvent =
  | { type: "device"; device: ScannedDevice }
  | { type: "progress"; done: number; total: number }
  | { type: "resolving" };

export type PortSelection =
  | { type: "common" }
  | { type: "all" }
  /** Inclusive ranges; a single port is a range of one. */
  | { type: "custom"; ranges: [number, number][] };

export type PortEvent =
  | { type: "open"; port: number; service: string | null }
  | { type: "progress"; done: number; total: number };

export interface PublicIp {
  ipv4: string | null;
  ipv6: string | null;
  isp: string | null;
  country: string | null;
  flag: string | null;
}

export interface ScanTarget {
  interface: string;
  from: string;
  to: string;
}

function channel<T>(onEvent: (event: T) => void) {
  const result = new Channel<T>();
  result.onmessage = onEvent;
  return result;
}

export const listInterfaces = () => invoke<NetInterface[]>("list_interfaces");

/** Resolves to `true` when the scan completed, `false` when it was stopped. */
export const startScan = (target: ScanTarget, onEvent: (e: ScanEvent) => void) =>
  invoke<boolean>("start_scan", { ...target, onEvent: channel(onEvent) });

export const stopScan = () => invoke<void>("stop_scan");

/** Resolves to `true` when the scan completed, `false` when it was stopped. */
export const startPortScan = (ip: string, selection: PortSelection, onEvent: (e: PortEvent) => void) =>
  invoke<boolean>("start_port_scan", { ip, selection, onEvent: channel(onEvent) });

export const stopPortScan = () => invoke<void>("stop_port_scan");

export const lookupPublicIp = () => invoke<PublicIp>("lookup_public_ip");
