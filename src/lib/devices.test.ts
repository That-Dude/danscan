import { describe, expect, it } from "vitest";
import type { ScannedDevice } from "./api";
import { cellText, hostname, markOffline, mergeDevice, parseIp, rangeError, visibleDevices } from "./devices";

const scanned = (ip: string, extra: Partial<ScannedDevice> = {}): ScannedDevice => ({
  ip,
  ipv6: [],
  mac: null,
  vendor: null,
  pingMs: 1,
  model: null,
  dnsName: null,
  mdnsNames: [],
  smbName: null,
  smbDomain: null,
  ...extra,
});
const device = (ip: string, extra?: Partial<ScannedDevice>, now = 0) =>
  mergeDevice(undefined, scanned(ip, extra), now);

describe("ranges", () => {
  it("validates addresses", () => {
    expect(parseIp("192.168.0.1")).toBe(0xc0a80001);
    for (const bad of ["1.2.3", "1.2.3.256", "1.2.3.4.5", "a.b.c.d", "1..2.3", "01.2.3.4"]) {
      expect(parseIp(bad)).toBeNull();
    }
  });

  it("validates ranges", () => {
    expect(rangeError("10.0.0.1", "10.0.0.254")).toBeNull();
    expect(rangeError("10.0.0.0", "10.0.255.255")).toBeNull();
    expect(rangeError("10.0.0.0", "10.1.0.0")).not.toBeNull();
    expect(rangeError("10.0.0.2", "10.0.0.1")).not.toBeNull();
    expect(rangeError("10.0.0.2", "")).not.toBeNull();
  });
});

describe("devices", () => {
  it("prefers the user's hostname, then mDNS, DNS and SMB", () => {
    const d = device("10.0.0.1", { mac: "m", mdnsNames: ["mdns"], dnsName: "dns", smbName: "smb" });
    expect(hostname(d, { m: { hostname: "mine" } })).toBe("mine");
    expect(hostname(d, {})).toBe("mdns");
    expect(hostname({ ...d, mdnsNames: [] }, {})).toBe("dns");
  });

  it("keeps earlier facts, unless another device took the address", () => {
    const known = device("10.0.0.1", { mac: "a", dnsName: "old" });
    expect(mergeDevice(known, scanned("10.0.0.1"), 5)).toMatchObject({ mac: "a", dnsName: "old", lastSeen: 5 });
    expect(mergeDevice(known, scanned("10.0.0.1", { mac: "b" }), 5).dnsName).toBeNull();
  });

  it("marks only missed devices inside the scanned range", () => {
    const list = [device("10.0.0.1", {}, 1), device("10.0.0.2", {}, 9), device("10.0.1.1", {}, 1)];
    const range = { interface: "en0", from: "10.0.0.1", to: "10.0.0.254" };
    expect(markOffline(list, range, 5).map((d) => d.offline)).toEqual([true, false, false]);
  });

  it("sorts addresses numerically and keeps blanks last", () => {
    const list = [device("10.0.0.10", { vendor: "B" }), device("10.0.0.9"), device("10.0.0.2", { vendor: "A" })];
    const order = (column: "ip" | "vendor", descending: boolean) =>
      visibleDevices(list, {}, "", { column, descending }).map((d) => d.ip);
    expect(order("ip", false)).toEqual(["10.0.0.2", "10.0.0.9", "10.0.0.10"]);
    expect(order("vendor", true)).toEqual(["10.0.0.10", "10.0.0.2", "10.0.0.9"]);
  });

  it("explains why a software-assigned MAC address has no vendor", () => {
    const vendor = (mac: string | null) => cellText(device("10.0.0.1", { mac }), "vendor", {});
    expect(vendor("9e:00:00:11:22:33")).toBe("Locally administered");
    expect(vendor("00:00:00:11:22:33")).toBe("");
    expect(vendor(null)).toBe("");
  });

  it("searches names and comments", () => {
    const list = [device("10.0.0.1", { mac: "m" }), device("10.0.0.2", { mdnsNames: ["a", "Lounge"] })];
    const search = (text: string) =>
      visibleDevices(list, { m: { comment: "In the attic" } }, text, { column: "ip", descending: false }).length;
    expect(search("ATTIC")).toBe(1);
    expect(search("lounge")).toBe(1);
    expect(search("nothing")).toBe(0);
  });
});
