// Keystead's own dropdown (no native <select>: its open list is drawn by the
// operating system and looks like Windows, not like the app). It follows the
// WAI-ARIA "select-only combobox" pattern: the focus stays on the button,
// the list is announced through aria-activedescendant.
//
// Keyboard: ↑/↓, Alt+↓, Enter, Space open the list; in it ↑/↓/Home/End/
// PageUp/PageDown move, Enter/Space pick, Esc or Tab closes. Typing letters
// finds the next matching option without changing the saved selection.

import { useEffect, useId, useMemo, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { Check, ChevronDown } from "lucide-react";
import { useEscapeLayer, useOutsideClick } from "../lib/layers";
import { useFloating } from "../lib/floating";
import { classNames } from "../lib/utils";

export interface SelectOption<T extends string> {
  value: T;
  label: string;
  disabled?: boolean;
  /** Options with the same group are listed under that heading. */
  group?: string;
  /** Shown in front of the label (list and button). */
  icon?: ReactNode;
  /** Small text after the label in the list. */
  hint?: string;
}

export function Select<T extends string>({
  value,
  onChange,
  options,
  size = "md",
  id,
  disabled,
  ariaLabel,
  ariaLabelledBy,
  className,
  placeholder,
  variant = "input",
  icon,
}: {
  value: T;
  onChange: (value: T) => void;
  options: SelectOption<T>[];
  size?: "sm" | "md" | "lg";
  id?: string;
  disabled?: boolean;
  ariaLabel?: string;
  ariaLabelledBy?: string;
  className?: string;
  /** Shown on the button when no option has `value`. */
  placeholder?: string;
  /** `chip`: the small pill in the editor's header. */
  variant?: "input" | "chip";
  /** Leading icon on the button (overrides the option's icon). */
  icon?: ReactNode;
}) {
  const listId = useId();
  const triggerId = id ?? `${listId}-trigger`;
  const buttonRef = useRef<HTMLButtonElement>(null);
  const listRef = useRef<HTMLDivElement>(null);
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(-1);
  const typeahead = useRef({ text: "", at: 0 });

  const selectedIndex = options.findIndex((o) => o.value === value);
  const selected = selectedIndex >= 0 ? options[selectedIndex] : undefined;
  const enabled = useMemo(() => options.map((o, i) => (o.disabled ? -1 : i)).filter((i) => i >= 0), [options]);

  useFloating(buttonRef, listRef, open, { matchWidth: true });

  const close = (refocus = true) => {
    setOpen(false);
    if (refocus) buttonRef.current?.focus();
  };
  useEscapeLayer(() => close(), open);
  useOutsideClick([buttonRef, listRef], () => close(false), open);

  // Open on the selected option.
  const openList = (at?: number) => {
    if (disabled || options.length === 0) return;
    setActive(at ?? (selectedIndex >= 0 && !options[selectedIndex]?.disabled ? selectedIndex : (enabled[0] ?? -1)));
    setOpen(true);
  };

  useEffect(() => {
    if (!open || active < 0) return;
    const el = listRef.current?.querySelector<HTMLElement>(`[data-index="${active}"]`);
    el?.scrollIntoView({ block: "nearest" });
  }, [open, active]);

  const pick = (index: number) => {
    const opt = options[index];
    if (!opt || opt.disabled) return;
    if (opt.value !== value) onChange(opt.value);
    close();
  };

  const step = (from: number, delta: number): number => {
    if (enabled.length === 0) return -1;
    const pos = enabled.indexOf(from);
    if (pos < 0) return delta > 0 ? (enabled[0] ?? -1) : (enabled[enabled.length - 1] ?? -1);
    const next = Math.max(0, Math.min(enabled.length - 1, pos + delta));
    return enabled[next] ?? -1;
  };

  const findByText = (key: string): number => {
    const now = Date.now();
    const t = typeahead.current;
    t.text = now - t.at > 700 ? key : t.text + key;
    t.at = now;
    const query = t.text.toLocaleLowerCase();
    const start = open ? active : selectedIndex;
    const order = [...enabled.filter((i) => i > start), ...enabled.filter((i) => i <= start)];
    // Repeating one letter cycles through the options starting with it.
    const single = query.length > 1 && [...query].every((c) => c === query[0]) ? query[0]! : query;
    if (single !== query) {
      return order.find((i) => options[i]!.label.toLocaleLowerCase().startsWith(single)) ?? -1;
    }
    const fromCurrent = [...(enabled.includes(start) ? [start] : []), ...order.filter((i) => i !== start)];
    return fromCurrent.find((i) => options[i]!.label.toLocaleLowerCase().startsWith(query)) ?? -1;
  };

  const onKeyDown = (e: React.KeyboardEvent<HTMLElement>) => {
    if (disabled) return;
    if (e.ctrlKey || e.metaKey) {
      // Ctrl+Enter belongs to the editor's save shortcut.
      if (e.key === "Enter") e.preventDefault();
      return;
    }
    if (!open) {
      if (e.key === "ArrowDown" || e.key === "ArrowUp" || e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        openList();
        return;
      }
      if (e.key.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey) {
        const hit = findByText(e.key);
        if (hit >= 0) openList(hit);
      }
      return;
    }
    switch (e.key) {
      case "ArrowDown":
        e.preventDefault();
        setActive((a) => step(a, 1));
        break;
      case "ArrowUp":
        e.preventDefault();
        if (e.altKey) pick(active);
        else setActive((a) => step(a, -1));
        break;
      case "PageDown":
        e.preventDefault();
        setActive((a) => step(a, 8));
        break;
      case "PageUp":
        e.preventDefault();
        setActive((a) => step(a, -8));
        break;
      case "Home":
        e.preventDefault();
        setActive(enabled[0] ?? -1);
        break;
      case "End":
        e.preventDefault();
        setActive(enabled[enabled.length - 1] ?? -1);
        break;
      case "Enter":
      case " ":
        e.preventDefault();
        pick(active);
        break;
      case "Tab":
        close(e.currentTarget === listRef.current);
        break;
      default:
        if (e.key.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey) {
          const hit = findByText(e.key);
          if (hit >= 0) setActive(hit);
        }
    }
  };

  const shownIcon = icon ?? selected?.icon;
  let lastGroup: string | undefined;

  return (
    <div
      className={classNames("select-wrap", size === "sm" && "sm", size === "lg" && "lg", variant === "chip" && "chip-select", className)}
      onBlur={(e) => {
        if (!buttonRef.current?.contains(e.relatedTarget) && !listRef.current?.contains(e.relatedTarget)) close(false);
      }}
    >
      <button
        ref={buttonRef}
        id={triggerId}
        type="button"
        className={classNames("select-button", variant === "input" && "input", open && "open")}
        role="combobox"
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-controls={open ? listId : undefined}
        aria-activedescendant={open && active >= 0 ? `${listId}-${active}` : undefined}
        aria-label={ariaLabel}
        aria-labelledby={ariaLabelledBy}
        disabled={disabled}
        onClick={() => (open ? close() : openList())}
        onKeyDown={onKeyDown}
      >
        {shownIcon && <span className="select-icon">{shownIcon}</span>}
        <span className={classNames("select-value", !selected && "placeholder")}>{selected?.label ?? placeholder ?? ""}</span>
        <ChevronDown className="select-chevron" aria-hidden />
      </button>
      {open &&
        createPortal(
          <div
            ref={listRef}
            id={listId}
            className={classNames("select-list", size === "sm" && "sm")}
            role="listbox"
            data-portal-layer=""
            aria-label={ariaLabel}
            aria-labelledby={ariaLabelledBy ?? (ariaLabel ? undefined : triggerId)}
            aria-activedescendant={active >= 0 ? `${listId}-${active}` : undefined}
            tabIndex={-1}
            onKeyDown={onKeyDown}
          >
            {options.map((opt, i) => {
              const heading = opt.group && opt.group !== lastGroup ? opt.group : null;
              lastGroup = opt.group;
              return (
                <div key={`${opt.group ?? ""}:${opt.value}`} role="presentation">
                  {heading && (
                    <div className="select-group" role="presentation">
                      {heading}
                    </div>
                  )}
                  <div
                    id={`${listId}-${i}`}
                    data-index={i}
                    role="option"
                    aria-selected={opt.value === value}
                    aria-disabled={opt.disabled || undefined}
                    className={classNames("select-option", i === active && "active", opt.value === value && "selected")}
                    onMouseDown={(e) => e.preventDefault()}
                    onMouseEnter={() => !opt.disabled && setActive(i)}
                    onClick={() => pick(i)}
                  >
                    {opt.icon && <span className="select-icon">{opt.icon}</span>}
                    <span className="select-option-label">{opt.label}</span>
                    {opt.hint && <span className="select-option-hint">{opt.hint}</span>}
                    {opt.value === value && <Check className="select-check" aria-hidden />}
                  </div>
                </div>
              );
            })}
          </div>,
          document.body,
        )}
    </div>
  );
}
