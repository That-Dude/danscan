import { useState } from "react";
import { Trash2 } from "lucide-react";
import type { Device } from "@/lib/devices";
import { expandUrl, urlTemplate } from "@/lib/urls";
import { Button, inputClass, Modal } from "./ui";

interface Props {
  device: Device;
  templates: string[];
  onChange: (templates: string[]) => void;
  onClose: () => void;
}

export function UrlsDialog({ device, templates, onChange, onClose }: Props) {
  const [text, setText] = useState(`http://${device.ip}:`);
  const template = urlTemplate(text, device.ip);
  return (
    <Modal label="Add URL" onClose={onClose} className="w-[420px]">
      <form
        onSubmit={(event) => {
          event.preventDefault();
          if (!template) return;
          if (!templates.includes(template)) onChange([...templates, template]);
          onClose();
        }}
      >
        <label htmlFor="new-url" className="mb-3 block text-[13px] font-bold">
          New URL for {device.ip}
        </label>
        <input
          id="new-url"
          autoFocus
          autoComplete="off"
          spellCheck={false}
          value={text}
          onChange={(event) => setText(event.target.value)}
          className={`${inputClass} w-full`}
        />
        {templates.length > 0 && (
          <ul aria-label="Saved URLs" className="mt-3 max-h-40 overflow-y-auto">
            {templates.map((saved) => (
              <li key={saved} className="flex items-center gap-2 py-0.5">
                <span className="min-w-0 flex-1 truncate">{expandUrl(saved, device.ip)}</span>
                <button
                  type="button"
                  aria-label={`Delete ${expandUrl(saved, device.ip)}`}
                  onClick={() => onChange(templates.filter((t) => t !== saved))}
                  className="p-1"
                >
                  <Trash2 size={14} />
                </button>
              </li>
            ))}
          </ul>
        )}
        <div className="mt-4 flex justify-end gap-3">
          <Button onClick={onClose}>Cancel</Button>
          <Button primary type="submit" disabled={!template}>
            Add
          </Button>
        </div>
      </form>
    </Modal>
  );
}
