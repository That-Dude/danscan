import type { ReactElement } from "react";
import * as Menu from "@radix-ui/react-context-menu";
import { Check } from "lucide-react";
import { COLUMNS, DEFAULT_COLUMN_PREFS, toggleColumn, type ColumnPrefs } from "@/lib/columns";
import { cn, menuClass, menuItemClass } from "./ui";

interface Props {
  prefs: ColumnPrefs;
  onChange: (prefs: ColumnPrefs) => void;
  /** The element that opens the menu when right-clicked. */
  children: ReactElement;
}

export function HeaderMenu({ prefs, onChange, children }: Props) {
  const onlyOneLeft = prefs.hidden.length === COLUMNS.length - 1;
  return (
    <Menu.Root>
      <Menu.Trigger asChild>{children}</Menu.Trigger>
      <Menu.Portal>
        <Menu.Content className={menuClass}>
          {COLUMNS.map((column) => {
            const shown = !prefs.hidden.includes(column.id);
            return (
              <Menu.CheckboxItem
                key={column.id}
                checked={shown}
                disabled={shown && onlyOneLeft}
                onCheckedChange={() => onChange(toggleColumn(prefs, column.id))}
                // Stay open, so several columns can be changed in one go.
                onSelect={(event) => event.preventDefault()}
                className={menuItemClass}
              >
                <Check size={13} className={cn(!shown && "invisible")} />
                {column.label}
              </Menu.CheckboxItem>
            );
          })}
          <Menu.Separator className="my-1 h-px bg-line" />
          <Menu.Item className={cn(menuItemClass, "pl-[29px]")} onSelect={() => onChange(DEFAULT_COLUMN_PREFS)}>
            Reset Columns
          </Menu.Item>
        </Menu.Content>
      </Menu.Portal>
    </Menu.Root>
  );
}
