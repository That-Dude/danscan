import type { ReactElement } from "react";
import * as Menu from "@radix-ui/react-context-menu";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { openUrl } from "@tauri-apps/plugin-opener";
import { ChevronRight, Copy } from "lucide-react";
import type { Column } from "@/lib/columns";
import { cellText, hostname, noteKey, type Device, type Notes } from "@/lib/devices";
import { deviceUrls } from "@/lib/urls";
import { cn, menuClass, menuItemClass } from "./ui";

interface Props {
  /** The selected device; right-clicking a row selects it first. */
  device: Device | undefined;
  notes: Notes;
  /** Shown columns, which "Copy" puts on the clipboard. */
  columns: Column[];
  onAddUrl: () => void;
  onError: (message: string) => void;
  children: ReactElement;
}

const separator = <Menu.Separator className="my-1 h-px bg-line" />;
const indented = cn(menuItemClass, "pl-[29px]");

export function RowMenu({ device, notes, columns, onAddUrl, onError, children }: Props) {
  const attempt = (action: Promise<void>) => void action.catch((e: unknown) => onError(String(e)));
  const copy = (text: string) => attempt(writeText(text));

  const fields: [string, string][] = device
    ? [
        ["Copy IP Address", device.ip],
        ["Copy MAC Address", device.mac ?? ""],
        ["Copy Hostname", hostname(device, notes)],
        ["Copy Vendor", device.vendor ?? ""],
      ]
    : [];

  return (
    <Menu.Root>
      <Menu.Trigger asChild>{children}</Menu.Trigger>
      <Menu.Portal>
        {device && (
          <Menu.Content className={menuClass}>
            <Menu.Sub>
              <Menu.SubTrigger className={cn(indented, "data-[state=open]:bg-accent")}>
                Open in Browser <ChevronRight size={14} className="ml-auto" />
              </Menu.SubTrigger>
              <Menu.Portal>
                <Menu.SubContent className={menuClass} sideOffset={4}>
                  <Menu.Item className={menuItemClass} onSelect={onAddUrl}>
                    Add New URL…
                  </Menu.Item>
                  {separator}
                  {deviceUrls(device, notes[noteKey(device)]?.urls).map((url) => (
                    <Menu.Item key={url} className={menuItemClass} onSelect={() => attempt(openUrl(url))}>
                      {url}
                    </Menu.Item>
                  ))}
                </Menu.SubContent>
              </Menu.Portal>
            </Menu.Sub>
            {separator}
            <Menu.Item
              className={menuItemClass}
              onSelect={() => copy(columns.map((column) => cellText(device, column.id, notes)).join("\t"))}
            >
              <Copy size={13} /> Copy
            </Menu.Item>
            {fields.map(([label, value]) => (
              <Menu.Item key={label} className={indented} disabled={!value} onSelect={() => copy(value)}>
                {label}
              </Menu.Item>
            ))}
          </Menu.Content>
        )}
      </Menu.Portal>
    </Menu.Root>
  );
}
