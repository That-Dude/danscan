import { useState } from "react";
import { Button, inputClass, Modal } from "./ui";

interface Props {
  ip: string;
  current: string;
  detected: string;
  onSave: (hostname: string) => void;
  onClose: () => void;
}

export function EditHostnameDialog({ ip, current, detected, onSave, onClose }: Props) {
  const [text, setText] = useState(current);
  return (
    <Modal label="Edit hostname" onClose={onClose} className="w-96">
      <form
        onSubmit={(event) => {
          event.preventDefault();
          onSave(text.trim());
        }}
      >
        <label htmlFor="hostname" className="mb-3 block text-[13px] font-bold">
          Hostname for {ip}
        </label>
        <input
          id="hostname"
          autoFocus
          autoComplete="off"
          spellCheck={false}
          value={text}
          placeholder={detected}
          onChange={(event) => setText(event.target.value)}
          className={`${inputClass} w-full`}
        />
        <p className="mt-2 text-dim">Leave empty to use the detected name. This changes only what DanScan shows.</p>
        <div className="mt-4 flex justify-end gap-3">
          <Button onClick={onClose}>Cancel</Button>
          <Button primary type="submit">
            Save
          </Button>
        </div>
      </form>
    </Modal>
  );
}
