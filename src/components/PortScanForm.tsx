import type { PortSelection } from "@/lib/api";
import { parsePorts, type PortMode } from "@/lib/ports";
import { Button, cn, inputClass } from "./ui";

const MODES: { id: PortMode; label: string }[] = [
  { id: "common", label: "Common ports" },
  { id: "all", label: "All ports" },
  { id: "custom", label: "Custom ports" },
];

interface Props {
  /** No device is selected. */
  disabled: boolean;
  running: boolean;
  mode: PortMode;
  onMode: (mode: PortMode) => void;
  custom: string;
  onCustom: (text: string) => void;
  onScan: (selection: PortSelection) => void;
  onStop: () => void;
}

export function PortScanForm(props: Props) {
  const { mode, custom, running } = props;
  const ranges = parsePorts(custom);
  const selection: PortSelection | null =
    mode !== "custom" ? { type: mode } : ranges && { type: "custom", ranges };
  const invalid = mode === "custom" && custom.trim() !== "" && !ranges;

  return (
    <form
      className="mb-2 border-b border-line px-2 pb-3"
      onSubmit={(event) => {
        event.preventDefault();
        if (selection && !props.disabled && !running) props.onScan(selection);
      }}
    >
      <h2 className="mb-2 text-[13px] font-bold">Port Scan</h2>
      <fieldset disabled={running} className="mb-2.5 disabled:opacity-50">
        <legend className="mb-1 text-dim">Configure scan</legend>
        {MODES.map(({ id, label }) => (
          <label key={id} className="flex items-center gap-2 py-0.5">
            <input type="radio" name="ports" checked={mode === id} onChange={() => props.onMode(id)} />
            {label}
          </label>
        ))}
        {mode === "custom" && (
          <>
            <input
              autoFocus
              aria-label="Ports to scan"
              aria-invalid={invalid}
              aria-describedby="ports-hint"
              autoComplete="off"
              spellCheck={false}
              placeholder="22, 80, 8000-8100"
              value={custom}
              onChange={(event) => props.onCustom(event.target.value)}
              className={cn(inputClass, "mt-1 w-full")}
            />
            <p id="ports-hint" className={cn("mt-1 text-[11px] text-dim", invalid && "text-silent")}>
              Ports from 1 to 65535, or ranges, separated by commas.
            </p>
          </>
        )}
      </fieldset>
      {running ? (
        <Button onClick={props.onStop} className="w-full">
          Stop
        </Button>
      ) : (
        <Button primary type="submit" disabled={props.disabled || !selection} className="w-full">
          Scan
        </Button>
      )}
    </form>
  );
}
