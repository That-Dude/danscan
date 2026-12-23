import { useRef, useState, type KeyboardEvent, type PointerEvent } from "react";
import { ChevronDown, ChevronUp } from "lucide-react";
import { cellText, status, type Device, type Notes, type Sort } from "@/lib/devices";
import { visibleColumns, withWidth, type Column, type ColumnPrefs } from "@/lib/columns";
import { HeaderMenu } from "./HeaderMenu";
import { RowMenu } from "./RowMenu";
import { cn, StatusDot } from "./ui";

/** Cell padding, divider, and a little slack for sub-pixel rounding. */
const CELL_EXTRA = 20;
/** Also leaves room for the sort arrow on both sides of a centred label. */
const HEADER_EXTRA = 40;

/** The width of the widest line, in the font of `like`. */
function textWidth(like: Element, lines: string[]): number {
  const probe = document.createElement("div");
  const { fontFamily, fontSize, fontWeight, letterSpacing } = getComputedStyle(like);
  Object.assign(probe.style, { fontFamily, fontSize, fontWeight, letterSpacing });
  Object.assign(probe.style, { position: "absolute", visibility: "hidden", whiteSpace: "pre", width: "max-content" });
  probe.textContent = lines.join("\n");
  document.body.append(probe);
  const { width } = probe.getBoundingClientRect();
  probe.remove();
  return width;
}

interface Props {
  devices: Device[];
  notes: Notes;
  sort: Sort;
  selected: string | null;
  empty: string;
  columnPrefs: ColumnPrefs;
  onColumnPrefs: (prefs: ColumnPrefs) => void;
  onSort: (sort: Sort) => void;
  onSelect: (ip: string) => void;
  onOpen: () => void;
  onAddUrl: () => void;
  onError: (message: string) => void;
}

export function DeviceTable(props: Props) {
  const { devices, notes, sort, selected, empty, columnPrefs, onSort, onSelect, onOpen } = props;
  const body = useRef<HTMLTableSectionElement>(null);

  // Kept here while dragging, and saved when the divider is released.
  const [dragged, setDragged] = useState<ColumnPrefs | null>(null);
  const columns = visibleColumns(dragged ?? columnPrefs);
  const totalWidth = columns.reduce((sum, column) => sum + column.width, 0);

  const startResize = (event: PointerEvent<HTMLElement>, column: Column) => {
    if (event.button !== 0) return;
    const handle = event.currentTarget;
    const startX = event.clientX;
    let latest: ColumnPrefs | null = null;
    handle.setPointerCapture(event.pointerId);
    handle.onpointermove = (move) => {
      latest = withWidth(columnPrefs, column.id, column.width + move.clientX - startX);
      setDragged(latest);
    };
    handle.onlostpointercapture = () => {
      handle.onpointermove = handle.onlostpointercapture = null;
      if (latest) props.onColumnPrefs(latest);
      setDragged(null);
    };
  };

  const fitToText = (header: HTMLElement, column: Column) => {
    const label = textWidth(header, [column.label]) + HEADER_EXTRA;
    // The ping column shows a dot instead of its text.
    const texts = column.id === "ping" ? [] : devices.map((d) => cellText(d, column.id, notes));
    const cells = textWidth(body.current!, texts) + CELL_EXTRA;
    props.onColumnPrefs(withWidth(columnPrefs, column.id, Math.ceil(Math.max(label, cells))));
  };

  const onKeyDown = (event: KeyboardEvent) => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (event.key === "Enter" && selected) onOpen();
    if (!step || devices.length === 0) return;
    event.preventDefault();
    const at = devices.findIndex((d) => d.ip === selected);
    const next = at < 0 ? 0 : Math.min(Math.max(at + step, 0), devices.length - 1);
    onSelect(devices[next].ip);
    body.current?.rows[next]?.scrollIntoView({ block: "nearest" });
  };

  return (
    <div className="relative min-w-0 flex-1">
      <div
        className="absolute inset-0 overflow-auto focus-visible:outline-none"
        tabIndex={0}
        role="region"
        aria-label="Devices"
        onKeyDown={onKeyDown}
      >
        <table className="w-full table-fixed border-separate border-spacing-0" style={{ minWidth: totalWidth }}>
          <colgroup>
            {columns.map((column) => (
              <col key={column.id} style={{ width: column.width }} />
            ))}
            {/* Takes up whatever width is left over. */}
            <col />
          </colgroup>
          <HeaderMenu prefs={columnPrefs} onChange={props.onColumnPrefs}>
            <thead className="sticky top-0 z-10 bg-row">
              <tr>
                {columns.map((column) => {
                  const active = sort.column === column.id;
                  const Arrow = sort.descending ? ChevronDown : ChevronUp;
                  return (
                    <th
                      key={column.id}
                      aria-sort={active ? (sort.descending ? "descending" : "ascending") : undefined}
                      className="relative h-7 border-r border-b border-line p-0"
                    >
                      <button
                        type="button"
                        onClick={() => onSort({ column: column.id, descending: active && !sort.descending })}
                        className={cn(
                          "relative flex size-full items-center px-1.5 text-xs focus-visible:-outline-offset-2",
                          active ? "font-bold" : "font-medium",
                          !column.left && "justify-center",
                        )}
                      >
                        <span className="truncate">{column.label}</span>
                        {active && <Arrow aria-hidden size={11} className="absolute right-2 text-dim" />}
                      </button>
                      <div
                        aria-hidden
                        data-resize={column.id}
                        title="Drag to resize, double-click to fit"
                        onPointerDown={(event) => startResize(event, column)}
                        onDoubleClick={(event) => fitToText(event.currentTarget.parentElement!, column)}
                        className="absolute inset-y-0 right-0 z-10 w-2 cursor-col-resize touch-none hover:bg-accent-bright/60"
                      />
                    </th>
                  );
                })}
                <th aria-hidden className="border-b border-line p-0" />
              </tr>
            </thead>
          </HeaderMenu>
          <RowMenu
            device={devices.find((d) => d.ip === selected)}
            notes={notes}
            columns={columns}
            onAddUrl={props.onAddUrl}
            onError={props.onError}
          >
            <tbody ref={body} className="font-mono text-[11px]">
              {devices.map((device) => {
                const isSelected = device.ip === selected;
                return (
                  <tr
                    key={device.ip}
                    data-selected={isSelected || undefined}
                    onClick={() => onSelect(device.ip)}
                    onContextMenu={() => onSelect(device.ip)}
                    onDoubleClick={onOpen}
                    className="odd:bg-row even:bg-row-alt data-selected:bg-accent"
                  >
                    {columns.map((column) => {
                      const text = cellText(device, column.id, notes);
                      return (
                        <td
                          key={column.id}
                          title={text || undefined}
                          className={cn(
                            "h-[23px] truncate border-r border-line/70 px-2",
                            !column.left && "text-center",
                            device.offline && !isSelected && "text-dim",
                          )}
                        >
                          {column.id === "ping" ? <StatusDot status={status(device)} className="align-middle" /> : text}
                        </td>
                      );
                    })}
                    <td aria-hidden />
                  </tr>
                );
              })}
            </tbody>
          </RowMenu>
        </table>
      </div>
      {devices.length === 0 && (
        <p className="pointer-events-none absolute inset-0 m-auto h-fit max-w-md px-6 text-center text-sm whitespace-pre-line text-dim">
          {empty}
        </p>
      )}
    </div>
  );
}
