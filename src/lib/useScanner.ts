import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import * as api from "./api";
import { markOffline, mergeDevice, type Device } from "./devices";

export type ScanState =
  | { phase: "idle" }
  | { phase: "sweeping"; done: number; total: number }
  | { phase: "resolving" };

export interface PortScanState {
  ip: string;
  done: number;
  total: number;
}

export function useScanner(onError: (message: string) => void) {
  const [devices, setDevices] = useState<ReadonlyMap<string, Device>>(new Map());
  const [scan, setScan] = useState<ScanState>({ phase: "idle" });
  const [portScan, setPortScan] = useState<PortScanState | null>(null);
  // Late events from a job that was replaced or stopped are ignored.
  const scanId = useRef(0);
  const portScanId = useRef(0);

  // A reload of the page leaves the backend's jobs running without a listener.
  useEffect(() => {
    void api.stopScan();
    void api.stopPortScan();
  }, []);

  const update = useCallback(
    (ip: string, change: (known: Device | undefined) => Device | undefined) =>
      setDevices((current) => {
        const changed = change(current.get(ip));
        return changed ? new Map(current).set(ip, changed) : current;
      }),
    [],
  );

  const start = useCallback(
    async (target: api.ScanTarget) => {
      const id = ++scanId.current;
      const startedAt = Date.now();
      setScan({ phase: "sweeping", done: 0, total: 0 });
      try {
        const completed = await api.startScan(target, (event) => {
          if (id !== scanId.current) return;
          if (event.type === "device") {
            const now = Date.now();
            update(event.device.ip, (known) => mergeDevice(known, event.device, now));
          } else if (event.type === "progress") {
            setScan({ phase: "sweeping", done: event.done, total: event.total });
          } else {
            setScan({ phase: "resolving" });
          }
        });
        if (completed && id === scanId.current) {
          setDevices((current) => {
            const marked = markOffline([...current.values()], target, startedAt);
            return new Map(marked.map((d) => [d.ip, d]));
          });
        }
      } catch (error) {
        if (id === scanId.current) onError(String(error));
      } finally {
        if (id === scanId.current) setScan({ phase: "idle" });
      }
    },
    [onError, update],
  );

  const stop = useCallback(() => {
    scanId.current++;
    setScan({ phase: "idle" });
    void api.stopScan();
  }, []);

  const startPorts = useCallback(
    async (ip: string, selection: api.PortSelection) => {
      const id = ++portScanId.current;
      setPortScan({ ip, done: 0, total: 0 });
      update(ip, (known) => known && { ...known, ports: null });
      try {
        const completed = await api.startPortScan(ip, selection, (event) => {
          if (id !== portScanId.current) return;
          if (event.type === "progress") {
            setPortScan({ ip, done: event.done, total: event.total });
          } else {
            const { port, service } = event;
            update(ip, (known) => {
              if (!known) return undefined;
              const ports = [...(known.ports ?? []), { port, service }];
              return { ...known, ports: ports.sort((a, b) => a.port - b.port) };
            });
          }
        });
        if (completed && id === portScanId.current) {
          update(ip, (known) => known && { ...known, ports: known.ports ?? [] });
        }
      } catch (error) {
        if (id === portScanId.current) onError(String(error));
      } finally {
        if (id === portScanId.current) setPortScan(null);
      }
    },
    [onError, update],
  );

  const stopPorts = useCallback(() => {
    portScanId.current++;
    setPortScan(null);
    void api.stopPortScan();
  }, []);

  const clear = useCallback(() => {
    stop();
    stopPorts();
    setDevices(new Map());
  }, [stop, stopPorts]);

  const list = useMemo(() => [...devices.values()], [devices]);
  return { devices: list, scan, portScan, start, stop, startPorts, stopPorts, clear };
}
