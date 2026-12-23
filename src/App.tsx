import { useCallback, useEffect, useMemo, useState } from "react";
import { ConfigDialog } from "@/components/ConfigDialog";
import { DetailsPanel } from "@/components/DetailsPanel";
import { DeviceTable } from "@/components/DeviceTable";
import { EditHostnameDialog } from "@/components/EditHostnameDialog";
import { UrlsDialog } from "@/components/UrlsDialog";
import { Toolbar } from "@/components/Toolbar";
import { listInterfaces, lookupPublicIp, type NetInterface, type PublicIp, type ScanTarget } from "@/lib/api";
import { hostname, noteKey, visibleDevices, type Note, type Notes, type Sort } from "@/lib/devices";
import { useScanner, type ScanState } from "@/lib/useScanner";
import { DEFAULT_COLUMN_PREFS, type ColumnPrefs } from "@/lib/columns";
import type { PortMode } from "@/lib/ports";
import { useStored } from "@/lib/useStored";

const defaultTarget = (item: NetInterface): ScanTarget => ({ interface: item.name, from: item.from, to: item.to });

function progressText(scan: ScanState): string {
  switch (scan.phase) {
    case "idle":
      return "";
    case "sweeping":
      return scan.total ? `Scanning… ${Math.floor((100 * scan.done) / scan.total)}%` : "Scanning…";
    case "resolving":
      return "Looking up names…";
  }
}

export default function App() {
  const [error, setError] = useState<string | null>(null);
  const scanner = useScanner(setError);
  const [interfaces, setInterfaces] = useState<NetInterface[]>([]);
  const [target, setTarget] = useState<ScanTarget | null>(null);
  const [scanned, setScanned] = useState(false);
  const [dialog, setDialog] = useState<"config" | "hostname" | "urls" | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [search, setSearch] = useState("");
  const [sort, setSort] = useState<Sort>({ column: "ip", descending: false });
  const [publicIp, setPublicIp] = useState<PublicIp | null>(null);
  const [publicIpBusy, setPublicIpBusy] = useState(false);

  const [notes, setNotes] = useStored<Notes>("notes", {});
  const [subranges, setSubranges] = useStored<ScanTarget[]>("subranges", []);
  const [columnPrefs, setColumnPrefs] = useStored<ColumnPrefs>("columns", DEFAULT_COLUMN_PREFS);
  const [portMode, setPortMode] = useState<PortMode>("common");
  const [customPorts, setCustomPorts] = useStored("customPorts", "");
  const [detailsOpen, setDetailsOpen] = useStored("detailsOpen", true);

  /** Networks come and go, so this runs at launch and whenever Config opens. */
  const refreshInterfaces = useCallback(async () => {
    try {
      const found = await listInterfaces();
      setInterfaces(found);
      setTarget((current) => {
        if (current && found.some((i) => i.name === current.interface)) return current;
        // The interface with the default route comes first.
        return found[0] ? defaultTarget(found[0]) : null;
      });
    } catch (e) {
      setError(String(e));
    }
  }, []);

  useEffect(() => void refreshInterfaces(), [refreshInterfaces]);

  const startScan = (next: ScanTarget) => {
    setTarget(next);
    setDialog(null);
    setError(null);
    setScanned(true);
    void scanner.start(next);
  };

  const rows = useMemo(
    () => visibleDevices(scanner.devices, notes, search, sort),
    [scanner.devices, notes, search, sort],
  );
  const device = scanner.devices.find((d) => d.ip === selected);
  const scanning = scanner.scan.phase !== "idle";
  const current = interfaces.find((i) => i.name === target?.interface);
  const ownIp = current?.ip;
  const othersAnswered = scanner.devices.some((d) => d.ip !== ownIp && d.pingMs !== null);

  const saveNote = (change: Note) => {
    if (!device) return;
    const key = noteKey(device);
    setNotes({ ...notes, [key]: { ...notes[key], ...change } });
  };

  const fetchPublicIp = async () => {
    setPublicIpBusy(true);
    setError(null);
    try {
      setPublicIp(await lookupPublicIp());
    } catch (e) {
      setError(String(e));
    } finally {
      setPublicIpBusy(false);
    }
  };

  const emptyText = search
    ? "No devices match the search."
    : scanning
      ? "Scanning…"
      : target
        ? `Ready to scan ${current?.label ?? target.interface}.\nPress Start DanScan, or choose another network in Config.`
        : "No usable network interface found.\nConnect to a network, then open Config.";

  const { portScan } = scanner;
  const portScanText =
    portScan && `Scanning ports of ${portScan.ip}… ${Math.floor((100 * portScan.done) / (portScan.total || 1))}%`;

  const permissionHint =
    scanned && !scanning && !othersAnswered && navigator.userAgent.includes("Mac")
      ? "No other device answered. Check that DanScan is allowed in System Settings › Privacy & Security › Local Network."
      : null;

  return (
    <div className="flex h-full flex-col">
      <Toolbar
        title={target ? `Scan from ${target.from} to ${target.to}` : "DanScan"}
        scanning={scanning}
        canScan={target !== null}
        canEdit={device !== undefined}
        canClear={scanner.devices.length > 0}
        interfaces={interfaces}
        selectedInterface={target?.interface}
        search={search}
        detailsOpen={detailsOpen}
        onScan={() => target && startScan(target)}
        onStop={scanner.stop}
        onScanInterface={(item) => startScan(defaultTarget(item))}
        onEdit={() => setDialog("hostname")}
        onClear={() => {
          scanner.clear();
          setSelected(null);
          setScanned(false);
          setError(null);
        }}
        onConfig={() => void refreshInterfaces().then(() => setDialog("config"))}
        onSearch={setSearch}
        onToggleDetails={() => setDetailsOpen(!detailsOpen)}
      />

      <main className="flex min-h-0 flex-1">
        <DeviceTable
          devices={rows}
          notes={notes}
          sort={sort}
          selected={selected}
          empty={emptyText}
          columnPrefs={columnPrefs}
          onColumnPrefs={setColumnPrefs}
          onAddUrl={() => setDialog("urls")}
          onError={setError}
          onSort={setSort}
          onSelect={setSelected}
          onOpen={() => device && setDialog("hostname")}
        />
        {detailsOpen && (
          <DetailsPanel
            device={device}
            notes={notes}
            portScan={scanner.portScan}
            publicIp={publicIp}
            publicIpBusy={publicIpBusy}
            portMode={portMode}
            onPortMode={setPortMode}
            customPorts={customPorts}
            onCustomPorts={setCustomPorts}
            onPortScan={(selection) => {
              setError(null);
              if (device) void scanner.startPorts(device.ip, selection);
            }}
            onStopPortScan={scanner.stopPorts}
            onComment={(comment) => saveNote({ comment })}
            onLookupPublicIp={() => void fetchPublicIp()}
          />
        )}
      </main>

      <footer className="flex h-7 shrink-0 items-center gap-4 border-t border-black/40 bg-chrome px-4 text-[11px]">
        <span role="status" className="min-w-0 flex-1 truncate">
          {error ? (
            <span className="text-silent">{error}</span>
          ) : (
            progressText(scanner.scan) || portScanText || permissionHint
          )}
        </span>
        <span className="font-medium">Devices seen: {scanner.devices.length}</span>
      </footer>

      {dialog === "config" && (
        <ConfigDialog
          interfaces={interfaces}
          target={target}
          subranges={subranges}
          onSubranges={setSubranges}
          onScan={startScan}
          onClose={(next) => {
            if (next) setTarget(next);
            setDialog(null);
          }}
        />
      )}
      {dialog === "urls" && device && (
        <UrlsDialog
          device={device}
          templates={notes[noteKey(device)]?.urls ?? []}
          onChange={(urls) => saveNote({ urls })}
          onClose={() => setDialog(null)}
        />
      )}
      {dialog === "hostname" && device && (
        <EditHostnameDialog
          ip={device.ip}
          current={notes[noteKey(device)]?.hostname ?? ""}
          detected={hostname(device, {})}
          onSave={(name) => {
            saveNote({ hostname: name });
            setDialog(null);
          }}
          onClose={() => setDialog(null)}
        />
      )}
    </div>
  );
}
