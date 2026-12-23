import { expect, it } from "vitest";
import { mergeDevice } from "./devices";
import { deviceUrls, expandUrl, urlTemplate } from "./urls";

it("saves URLs independently of the device's address", () => {
  const template = urlTemplate("https://10.0.0.1:8006/ui", "10.0.0.1")!;
  expect(expandUrl(template, "10.0.0.9")).toBe("https://10.0.0.9:8006/ui");
  expect(urlTemplate("10.0.0.1:8080", "10.0.0.1")).toBe("http://{ip}:8080");
  expect(urlTemplate("http://10.0.0.10/", "10.0.0.1")).toBe("http://10.0.0.10/");
});

it("accepts only web addresses", () => {
  for (const bad of ["", "  ", "file:///etc/passwd", "javascript://x", "http://"]) {
    expect(urlTemplate(bad, "10.0.0.1"), bad).toBeNull();
  }
});

it("lists saved, standard, scanned and IPv6 addresses once", () => {
  const found = { ip: "10.0.0.1", ipv6: ["fe80::1", "2001:db8::1"], mac: null, vendor: null, pingMs: 1 };
  const names = { model: null, dnsName: null, mdnsNames: [], smbName: null, smbDomain: null };
  const device = mergeDevice(undefined, { ...found, ...names }, 0);
  device.ports = [{ port: 80, service: "http" }, { port: 22, service: "ssh" }, { port: 8006, service: "proxmox" }];
  expect(deviceUrls(device, ["http://{ip}:81"])).toEqual([
    "http://10.0.0.1:81",
    "http://10.0.0.1:80",
    "https://10.0.0.1:443",
    "https://10.0.0.1:8006",
    "http://[2001:db8::1]:80",
    "https://[2001:db8::1]:443",
  ]);
});
