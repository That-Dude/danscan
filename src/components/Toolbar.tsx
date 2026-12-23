import type { ReactNode } from "react";
import * as Menu from "@radix-ui/react-dropdown-menu";
import { Check, ChevronDown, PanelRight, Pencil, Play, Search, Settings, Square, Trash2 } from "lucide-react";
import type { NetInterface } from "@/lib/api";
import { cn, menuClass, menuItemClass } from "./ui";

const isMac = navigator.userAgent.includes("Mac");

interface Props {
  title: string;
  scanning: boolean;
  canScan: boolean;
  canEdit: boolean;
  canClear: boolean;
  interfaces: NetInterface[];
  selectedInterface: string | undefined;
  search: string;
  detailsOpen: boolean;
  onScan: () => void;
  onStop: () => void;
  onScanInterface: (item: NetInterface) => void;
  onEdit: () => void;
  onClear: () => void;
  onConfig: () => void;
  onSearch: (text: string) => void;
  onToggleDetails: () => void;
}

const round =
  "flex h-9 items-center justify-center rounded-full border border-line bg-row-alt/60 enabled:hover:bg-control disabled:opacity-40";

function Tool(props: {
  label: string;
  onClick: () => void;
  disabled?: boolean;
  pressed?: boolean;
  children: ReactNode;
}) {
  return (
    <div className="flex flex-col items-center gap-0.5">
      <button
        type="button"
        aria-label={props.label}
        aria-pressed={props.pressed}
        disabled={props.disabled}
        onClick={props.onClick}
        className={cn(round, "w-9", props.pressed && "bg-control")}
      >
        {props.children}
      </button>
      <span aria-hidden className="text-[11px] font-medium text-dim">
        {props.label}
      </span>
    </div>
  );
}

export function Toolbar(props: Props) {
  const scanLabel = props.scanning ? "Stop DanScan" : "Start DanScan";
  return (
    <header
      data-tauri-drag-region
      className={cn(
        "relative flex h-16 shrink-0 items-center gap-5 border-b border-black/40 bg-chrome pr-3",
        // Room for the window buttons, which macOS draws over the page.
        isMac ? "pl-24" : "pl-4",
      )}
    >
      <div className="flex flex-col items-center gap-0.5">
        <div className={cn(round, "overflow-hidden hover:bg-row-alt/60")}>
          <button
            type="button"
            aria-label={scanLabel}
            disabled={!props.scanning && !props.canScan}
            onClick={props.scanning ? props.onStop : props.onScan}
            className="flex h-full w-9 items-center justify-center enabled:hover:bg-control disabled:opacity-40"
          >
            {props.scanning ? <Square size={14} fill="currentColor" /> : <Play size={16} fill="currentColor" />}
          </button>
          <Menu.Root>
            <Menu.Trigger
              aria-label="Scan another interface"
              disabled={props.scanning || props.interfaces.length === 0}
              className="flex h-full w-8 items-center justify-center border-l border-line enabled:hover:bg-control disabled:opacity-40"
            >
              <ChevronDown size={15} />
            </Menu.Trigger>
            <Menu.Portal>
              <Menu.Content align="start" sideOffset={6} className={menuClass}>
                {props.interfaces.map((item) => (
                  <Menu.Item key={item.name} className={menuItemClass} onSelect={() => props.onScanInterface(item)}>
                    <Check size={13} className={cn(item.name !== props.selectedInterface && "invisible")} />
                    <span className="font-medium">{item.label}</span>
                    <span className="opacity-70">
                      {item.from} – {item.to}
                    </span>
                  </Menu.Item>
                ))}
              </Menu.Content>
            </Menu.Portal>
          </Menu.Root>
        </div>
        <span aria-hidden className="text-[11px] font-medium text-dim">
          {scanLabel}
        </span>
      </div>
      <Tool label="Edit Hostname" onClick={props.onEdit} disabled={!props.canEdit}>
        <Pencil size={16} fill="currentColor" />
      </Tool>
      <Tool label="Clear Results" onClick={props.onClear} disabled={!props.canClear}>
        <Trash2 size={16} />
      </Tool>
      <Tool label="Config" onClick={props.onConfig}>
        <Settings size={17} />
      </Tool>

      <h1 className="pointer-events-none min-w-0 flex-1 truncate text-center text-xs font-semibold">{props.title}</h1>

      <label className="flex items-center gap-2 text-dim">
        <Search size={15} />
        <input
          type="search"
          aria-label="Search"
          placeholder="Search"
          value={props.search}
          onChange={(event) => props.onSearch(event.target.value)}
          className="w-32 bg-transparent text-[13px] text-ink outline-none placeholder:text-dim"
        />
      </label>
      <Tool label="Details" onClick={props.onToggleDetails} pressed={props.detailsOpen}>
        <PanelRight size={17} />
      </Tool>
    </header>
  );
}
