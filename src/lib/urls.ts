import { sortedIpv6, type Device } from "./devices";

/** Stands for the device's address in saved URLs, so they survive a DHCP change. */
const IP = "{ip}";

/** Schemes for the web services a port scan can label. */
const WEB_SERVICES: Record<string, string> = {
  http: "http",
  https: "https",
  proxmox: "https",
  "home-assistant": "http",
  plex: "http",
  "node-red": "http",
};

export const expandUrl = (template: string, ip: string) => template.replaceAll(IP, ip);

/** Turns what the user typed into a template, or `null` if it is not a web address. */
export function urlTemplate(text: string, ip: string): string | null {
  const typed = text.trim();
  const withScheme = /^[a-z][a-z\d+.-]*:\/\//i.test(typed) ? typed : `http://${typed}`;
  if (!typed || !URL.canParse(withScheme)) return null;
  const url = new URL(withScheme);
  if (url.protocol !== "http:" && url.protocol !== "https:") return null;
  // Only a host that is exactly the device: 10.0.0.1 is also inside 10.0.0.10.
  return url.hostname === ip ? withScheme.replace(ip, IP) : withScheme;
}

/** Addresses to offer for a device, the user's own first. */
export function deviceUrls(device: Device, templates: string[] = []): string[] {
  const urls = templates.map((t) => expandUrl(t, device.ip));
  urls.push(`http://${device.ip}:80`, `https://${device.ip}:443`);
  for (const { port, service } of device.ports ?? []) {
    const scheme = service && WEB_SERVICES[service];
    if (scheme) urls.push(`${scheme}://${device.ip}:${port}`);
  }
  // Browsers cannot open link-local addresses, which need an interface name.
  const ipv6 = sortedIpv6(device).find((ip) => !ip.startsWith("fe80:"));
  if (ipv6) urls.push(`http://[${ipv6}]:80`, `https://[${ipv6}]:443`);
  return [...new Set(urls)];
}
