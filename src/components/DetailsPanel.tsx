import { useState, type ReactNode } from "react";
import type { PortSelection, PublicIp } from "@/lib/api";
import { formatLastSeen, hostname, noteKey, sortedIpv6, status, vendorText, type Device, type Notes } from "@/lib/devices";
import type { PortScanState } from "@/lib/useScanner";
import type { PortMode } from "@/lib/ports";
import { PortScanForm } from "./PortScanForm";
import { Button, inputClass, StatusDot } from "./ui";

interface Props {
  device: Device | undefined;
  notes: Notes;
  portScan: PortScanState | null;
  publicIp: PublicIp | null;
  publicIpBusy: boolean;
  portMode: PortMode;
  onPortMode: (mode: PortMode) => void;
  customPorts: string;
  onCustomPorts: (text: string) => void;
  onPortScan: (selection: PortSelection) => void;
  onStopPortScan: () => void;
  onComment: (text: string) => void;
  onLookupPublicIp: () => void;
}

function Field({ label, children }: { label: string; children?: ReactNode }) {
  return (
    <div className="grid grid-cols-[88px_1fr] gap-2 py-[3px] text-[11px]">
      <dt className="text-right">{label}:</dt>
      <dd className="selectable min-w-0 wrap-break-word">{children}</dd>
    </div>
  );
}

const lines = (values: string[]) => values.map((value) => <div key={value}>{value}</div>);

function CommentBox({ initial, onSave }: { initial: string; onSave: (text: string) => void }) {
  const [text, setText] = useState(initial);
  return (
    <textarea
      aria-label="Comments"
      rows={2}
      value={text}
      onChange={(event) => setText(event.target.value)}
      onBlur={() => text !== initial && onSave(text.trim())}
      className={`${inputClass} w-full resize-none px-1.5 text-[11px]`}
    />
  );
}

function Ports({ device, portScan }: { device: Device; portScan: PortScanState | null }) {
  const running = portScan?.ip === device.ip;
  const percent = running && portScan.total ? Math.floor((100 * portScan.done) / portScan.total) : 0;
  return (
    <>
      {lines((device.ports ?? []).map((p) => (p.service ? `${p.port} (${p.service})` : String(p.port))))}
      {running && <div className="text-dim">Scanning… {percent}%</div>}
      {!running && device.ports?.length === 0 && <div className="text-dim">No open ports found</div>}
    </>
  );
}

export function DetailsPanel(props: Props) {
  const { device, notes, portScan, publicIp } = props;
  return (
    <aside aria-label="Details" className="flex w-64 shrink-0 flex-col overflow-y-auto border-l border-line bg-chrome p-2">
      <PortScanForm
        disabled={!device}
        running={portScan !== null}
        mode={props.portMode}
        onMode={props.onPortMode}
        custom={props.customPorts}
        onCustom={props.onCustomPorts}
        onScan={props.onPortScan}
        onStop={props.onStopPortScan}
      />

      {device ? (
        <dl>
          <Field label="IPv4 Address">
            <StatusDot status={status(device)} className="mr-1.5 size-1.5 align-middle" />
            {device.ip}
          </Field>
          <Field label="IPv6 Addresses">{lines(sortedIpv6(device))}</Field>
          <Field label="MAC Address">{device.mac}</Field>
          <Field label="Hostname">{hostname(device, notes)}</Field>
          <Field label="Vendor">{vendorText(device)}</Field>
          <Field label="Identification">{device.model}</Field>
          <Field label="DNS Name">{device.dnsName}</Field>
          <Field label="mDNS Name">{lines(device.mdnsNames)}</Field>
          <Field label="SMB Name">{device.smbName}</Field>
          <Field label="SMB Domain">{device.smbDomain}</Field>
          <Field label="Ping">{device.pingMs !== null && `${device.pingMs.toFixed(1)} ms`}</Field>
          <Field label="Port Scan">
            <Ports device={device} portScan={portScan} />
          </Field>
          <Field label="Comments">
            <CommentBox
              key={noteKey(device)}
              initial={notes[noteKey(device)]?.comment ?? ""}
              onSave={props.onComment}
            />
          </Field>
          <Field label="Last Seen">{formatLastSeen(device.lastSeen, Date.now())}</Field>
        </dl>
      ) : (
        <p className="p-4 text-center text-dim">Select a device to see its details.</p>
      )}

      <dl className="mt-auto pt-4">
        <Field label="ISP">{publicIp?.isp}</Field>
        <Field label="Country">{publicIp && [publicIp.flag, publicIp.country].filter(Boolean).join(" ")}</Field>
        <Field label="Public IPv4">{publicIp?.ipv4}</Field>
        <Field label="Public IPv6">{publicIp?.ipv6}</Field>
        {!publicIp && (
          <div className="pt-1 text-center">
            <Button
              disabled={props.publicIpBusy}
              onClick={props.onLookupPublicIp}
              title="Contacts ipwho.is, which sees your public IP address"
            >
              {props.publicIpBusy ? "Looking up…" : "Look up via ipwho.is"}
            </Button>
          </div>
        )}
      </dl>
    </aside>
  );
}
