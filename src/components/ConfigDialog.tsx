import { useState } from "react";
import { Trash2 } from "lucide-react";
import type { NetInterface, ScanTarget } from "@/lib/api";
import { rangeError } from "@/lib/devices";
import { Button, inputClass, Modal } from "./ui";

interface Props {
  interfaces: NetInterface[];
  target: ScanTarget | null;
  subranges: ScanTarget[];
  onSubranges: (subranges: ScanTarget[]) => void;
  onScan: (target: ScanTarget) => void;
  onClose: (target: ScanTarget | null) => void;
}

const rangeKey = (range: { from: string; to: string }) => `${range.from}-${range.to}`;

export function ConfigDialog({ interfaces, target, subranges, onSubranges, onScan, onClose }: Props) {
  const [name, setName] = useState(target?.interface ?? interfaces[0]?.name ?? "");
  const [from, setFrom] = useState(target?.from ?? "");
  const [to, setTo] = useState(target?.to ?? "");

  const selected = interfaces.find((i) => i.name === name);
  const saved = subranges.filter((s) => s.interface === name);
  const current: ScanTarget = { interface: name, from: from.trim(), to: to.trim() };
  const error = rangeError(from, to);
  const savedKey = saved.some((s) => rangeKey(s) === rangeKey(current)) ? rangeKey(current) : "";
  const valid = Boolean(selected) && !error;

  const setRange = (range: { from: string; to: string }) => {
    setFrom(range.from);
    setTo(range.to);
  };

  const details: [string, string | null | undefined][] = [
    ["Name", selected?.friendlyName],
    ["MAC", selected?.mac],
    ["IP", selected?.ip],
    ["Mask", selected?.mask],
    ["Gateway", selected?.gateway],
  ];

  return (
    <Modal label="Config" onClose={() => onClose(null)} className="w-[680px]">
      <form
        onSubmit={(event) => {
          event.preventDefault();
          if (valid) onScan(current);
        }}
      >
        <div className="grid grid-cols-2 divide-x divide-line">
          <section className="pr-6">
            <h2 className="mb-4 text-center text-[13px] font-bold">All interfaces</h2>
            <select
              aria-label="Interface"
              value={name}
              onChange={(event) => {
                setName(event.target.value);
                const next = interfaces.find((i) => i.name === event.target.value);
                if (next) setRange(next);
              }}
              className={`${inputClass} w-full`}
            >
              {interfaces.map((i) => (
                <option key={i.name} value={i.name}>
                  {i.friendlyName && i.friendlyName !== i.label ? `${i.label} (${i.friendlyName})` : i.label}
                </option>
              ))}
            </select>
            <dl className="mt-3 grid grid-cols-[72px_1fr] gap-x-2 gap-y-1.5">
              {details.map(([label, value]) => (
                <div key={label} className="contents">
                  <dt className="text-right">{label}:</dt>
                  <dd className="selectable truncate">{value ?? "–"}</dd>
                </div>
              ))}
            </dl>
          </section>

          <section className="pl-6">
            <h2 className="mb-4 text-center text-[13px] font-bold">Configure subrange</h2>
            <div className="mb-3 flex items-center gap-2">
              <select
                aria-label="Saved subranges"
                value={savedKey}
                disabled={saved.length === 0}
                onChange={(event) => {
                  const range = saved.find((s) => rangeKey(s) === event.target.value);
                  if (range) setRange(range);
                }}
                className={`${inputClass} min-w-0 flex-1 disabled:opacity-50`}
              >
                <option value="">{saved.length ? "Saved subranges" : "No saved subranges"}</option>
                {saved.map((s) => (
                  <option key={rangeKey(s)} value={rangeKey(s)}>
                    {s.from} – {s.to}
                  </option>
                ))}
              </select>
              <button
                type="button"
                aria-label="Delete saved subrange"
                disabled={!savedKey}
                onClick={() =>
                  onSubranges(subranges.filter((s) => s.interface !== name || rangeKey(s) !== savedKey))
                }
                className="p-1 disabled:opacity-40"
              >
                <Trash2 size={16} />
              </button>
            </div>
            <div className="grid grid-cols-[40px_1fr_72px] items-center gap-2">
              <label htmlFor="range-from" className="text-right">
                From:
              </label>
              <input
                id="range-from"
                autoFocus
                autoComplete="off"
                spellCheck={false}
                value={from}
                onChange={(event) => setFrom(event.target.value)}
                aria-describedby="range-error"
                className={`${inputClass} min-w-0 font-medium`}
              />
              <Button disabled={!valid || Boolean(savedKey)} onClick={() => onSubranges([...subranges, current])}>
                Save
              </Button>
              <label htmlFor="range-to" className="text-right">
                To:
              </label>
              <input
                id="range-to"
                autoComplete="off"
                spellCheck={false}
                value={to}
                onChange={(event) => setTo(event.target.value)}
                aria-describedby="range-error"
                className={`${inputClass} min-w-0 font-medium`}
              />
              <Button disabled={!selected} onClick={() => selected && setRange(selected)}>
                Reset
              </Button>
            </div>
            <p id="range-error" role="status" className="mt-2 h-4 text-center text-silent">
              {selected ? error : "No usable network interface."}
            </p>
          </section>
        </div>
        <div className="mt-5 flex justify-center gap-5">
          <Button primary type="submit" disabled={!valid}>
            Scan
          </Button>
          {/* Closing keeps a valid choice, ready for the Start button. */}
          <Button onClick={() => onClose(valid ? current : null)}>Close</Button>
        </div>
      </form>
    </Modal>
  );
}
