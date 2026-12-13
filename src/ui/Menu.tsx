import { useEffect, useRef, useState, type Ref, type RefObject } from "react";
import { Button } from "./kit";

export interface MenuItem {
  label: string;
  onClick: () => void;
  disabled?: boolean;
}

const useDismiss = (
  open: boolean,
  close: () => void,
  rootRef: RefObject<HTMLDivElement | null>,
) => {
  useEffect(() => {
    if (!open) return;
    const onDown = (e: PointerEvent) => {
      if (!rootRef.current?.contains(e.target as Node)) close();
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") close();
    };
    document.addEventListener("pointerdown", onDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("pointerdown", onDown);
      document.removeEventListener("keydown", onKey);
    };
  }, [open, close, rootRef]);
};

const MenuList = ({
  items,
  onPick,
  className,
  ref,
}: {
  items: MenuItem[];
  onPick: () => void;
  className?: string;
  ref?: Ref<HTMLDivElement>;
}) => (
  <div ref={ref} className={className ? `menu-pop ${className}` : "menu-pop"} role="menu">
    {items.map((it) => (
      <Button
        role="menuitem"
        key={it.label}
        disabled={it.disabled}
        onClick={() => {
          onPick();
          it.onClick();
        }}
      >
        {it.label}
      </Button>
    ))}
  </div>
);

interface Props {
  label: string;
  items: MenuItem[];
}

export default function Menu({ label, items }: Props) {
  const [open, setOpen] = useState(false);
  const rootRef = useRef<HTMLDivElement>(null);
  useDismiss(open, () => setOpen(false), rootRef);
  return (
    <div className="menu-root" ref={rootRef}>
      <Button aria-expanded={open} onClick={() => setOpen(!open)}>
        {label}
      </Button>
      {open && <MenuList items={items} onPick={() => setOpen(false)} />}
    </div>
  );
}

interface ContextProps {
  x: number;
  y: number;
  items: MenuItem[];
  onClose: () => void;
}

export function ContextMenu({ x, y, items, onClose }: ContextProps) {
  const rootRef = useRef<HTMLDivElement>(null);
  useDismiss(true, onClose, rootRef);
  return (
    <MenuList
      ref={(el) => {
        rootRef.current = el;
        if (el) {
          el.style.setProperty("--menu-x", `${x * 100}%`);
          el.style.setProperty("--menu-y", `${y * 100}%`);
        }
      }}
      className="menu-context"
      items={items}
      onPick={onClose}
    />
  );
}
