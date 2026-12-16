// A suggestion list under a text field (Keystead's replacement for the native
// <datalist> popup). Keyboard navigation works from the field and the list.

import { useEffect, useRef, type FocusEventHandler, type KeyboardEventHandler, type ReactNode, type RefObject } from "react";
import { createPortal } from "react-dom";
import { useEscapeLayer } from "../lib/layers";
import { useFloating } from "../lib/floating";
import { classNames } from "../lib/utils";

export function Suggestions<T>({
  id,
  anchorRef,
  open,
  items,
  active,
  label,
  onHover,
  onPick,
  onClose,
  onBlur,
  onKeyDown,
  render,
}: {
  id: string;
  anchorRef: RefObject<HTMLElement | null>;
  open: boolean;
  items: T[];
  active: number;
  label: string;
  onHover: (index: number) => void;
  onPick: (item: T) => void;
  onClose: () => void;
  onBlur: FocusEventHandler<HTMLDivElement>;
  onKeyDown: KeyboardEventHandler<HTMLDivElement>;
  render: (item: T) => ReactNode;
}) {
  const listRef = useRef<HTMLDivElement>(null);
  useFloating(anchorRef, listRef, open, { matchWidth: true });
  useEscapeLayer(onClose, open);

  useEffect(() => {
    if (!open || active < 0) return;
    listRef.current?.querySelector<HTMLElement>(`[data-index="${active}"]`)?.scrollIntoView({ block: "nearest" });
  }, [open, active]);

  if (!open) return null;
  return createPortal(
    <div
      ref={listRef}
      id={id}
      className="select-list suggest-list"
      role="listbox"
      aria-label={label}
      aria-activedescendant={active >= 0 ? `${id}-${active}` : undefined}
      data-portal-layer=""
      tabIndex={-1}
      onBlur={onBlur}
      onKeyDown={onKeyDown}
    >
      {items.map((item, i) => (
        <div
          key={i}
          id={`${id}-${i}`}
          data-index={i}
          role="option"
          aria-selected={i === active}
          className={classNames("select-option", i === active && "active")}
          onMouseDown={(e) => e.preventDefault()}
          onMouseEnter={() => onHover(i)}
          onClick={() => onPick(item)}
        >
          {render(item)}
        </div>
      ))}
    </div>,
    document.body,
  );
}
