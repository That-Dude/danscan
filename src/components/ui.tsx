import { useEffect, useRef, type ComponentProps, type ReactNode } from "react";
import { clsx, type ClassValue } from "clsx";
import { twMerge } from "tailwind-merge";
import { STATUS_LABEL, type Status } from "@/lib/devices";

export const cn = (...classes: ClassValue[]) => twMerge(clsx(classes));

export const menuClass =
  "z-50 min-w-48 rounded-lg border border-line bg-dialog p-1 text-[13px] shadow-xl";
export const menuItemClass =
  "flex items-center gap-2 rounded-md px-2 py-1 outline-none data-[highlighted]:bg-accent data-[disabled]:opacity-40";
export const inputClass =
  "rounded-md border border-line bg-row px-2 py-1 text-[13px] text-ink placeholder:text-dim";

const DOT: Record<Status, string> = {
  online: "bg-online",
  silent: "bg-silent",
  offline: "bg-offline",
};

export function StatusDot({ status, className }: { status: Status; className?: string }) {
  return (
    <span
      role="img"
      aria-label={STATUS_LABEL[status]}
      title={STATUS_LABEL[status]}
      className={cn("inline-block size-2.5 rounded-full", DOT[status], className)}
    />
  );
}

export function Button({ primary, className, ...props }: ComponentProps<"button"> & { primary?: boolean }) {
  return (
    <button
      type="button"
      className={cn(
        "rounded-md px-3.5 py-1 text-[13px] font-medium disabled:opacity-40",
        primary ? "bg-accent-bright text-white active:bg-accent" : "bg-control active:bg-line",
        className,
      )}
      {...props}
    />
  );
}

/** A native modal, open for as long as it is rendered. */
export function Modal(props: { label: string; onClose: () => void; className?: string; children: ReactNode }) {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const dialog = ref.current!;
    dialog.showModal();
    return () => dialog.close();
  }, []);
  return (
    <dialog
      ref={ref}
      aria-label={props.label}
      // Not `onClose`: that also fires when the effect above cleans up.
      onCancel={(event) => {
        event.preventDefault();
        props.onClose();
      }}
      className={cn("m-auto rounded-xl border border-line bg-dialog p-6 text-ink shadow-2xl", props.className)}
    >
      {props.children}
    </dialog>
  );
}
