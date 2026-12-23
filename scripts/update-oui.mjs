// Rebuilds src-tauri/resources/oui.tsv (MAC prefix -> vendor) from the
// `oui-data` npm package, which tracks the IEEE registries.
// Refresh with: npm update oui-data && npm run update:oui
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const data = JSON.parse(readFileSync(require.resolve("oui-data"), "utf8"));
const lines = Object.entries(data)
  // The first line of each entry is the organisation, the rest is its address.
  .map(([prefix, entry]) => [prefix.toUpperCase(), entry.split("\n")[0].trim()])
  .filter(([, vendor]) => vendor)
  .sort(([a], [b]) => (a < b ? -1 : 1))
  .map((row) => row.join("\t"));

const out = new URL("../src-tauri/resources/oui.tsv", import.meta.url);
writeFileSync(out, lines.join("\n") + "\n");
console.log(`Wrote ${lines.length} vendors to ${out.pathname}`);
