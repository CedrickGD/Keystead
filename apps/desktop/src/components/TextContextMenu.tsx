// Keystead's own right-click menu for text fields and selectable text
// (desktop). The webview's built-in menu looks like Windows/Edge and offers
// browser entries ("Inspect", spelling, …) that do not belong in the app.
// Elsewhere the app shows no context menu at all (src/main.tsx).
//
// Copy and cut of revealed secrets use the protected clipboard, including
// keyboard shortcuts. Paste reads the clipboard through the
// backend (`read_clipboard_text`), because the webview's clipboard API would
// ask for a permission first.

import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { ClipboardPaste, Copy, Scissors, TextSelect, Undo2 } from "lucide-react";
import { useT } from "../i18n";
import { api } from "../lib/api";
import { useEscapeLayer, useOutsideClick } from "../lib/layers";
import { useToast } from "./Toasts";
import { selectedPreviewCopy } from "./PasswordText";

type TextControl = HTMLInputElement | HTMLTextAreaElement;

interface MenuState {
  x: number;
  y: number;
  /** The text field, or null for selectable text. */
  field: TextControl | null;
  /** The element that holds selectable text. */
  host: HTMLElement;
  hasSelection: boolean;
  editable: boolean;
  masked: boolean;
  canUndo: boolean;
  keyboard: boolean;
}

const TEXT_TYPES = new Set(["text", "search", "url", "email", "tel", "password", "number", ""]);
const SENSITIVE = "[data-sensitive]";

function textControlOf(node: EventTarget | null): TextControl | null {
  if (node instanceof HTMLTextAreaElement) return node;
  if (node instanceof HTMLInputElement && TEXT_TYPES.has(node.type)) return node;
  return null;
}

function isMasked(field: TextControl): boolean {
  return field.hasAttribute("data-masked") || (field instanceof HTMLInputElement && field.type === "password");
}

function commandEnabled(command: string): boolean {
  try {
    return document.queryCommandEnabled(command);
  } catch {
    return true;
  }
}

function selectionIn(host: HTMLElement): string {
  const sel = window.getSelection();
  if (!sel || sel.isCollapsed || sel.rangeCount === 0) return "";
  const range = sel.getRangeAt(0);
  return host.contains(range.commonAncestorContainer) ? sel.toString() : "";
}

function selectedFieldText(field: TextControl): string {
  return field.value.slice(field.selectionStart ?? 0, field.selectionEnd ?? 0);
}

function selectionIncludesSecret(): boolean {
  const selection = window.getSelection();
  if (!selection || selection.isCollapsed || !selection.rangeCount) return false;
  const range = selection.getRangeAt(0);
  return Array.from(document.querySelectorAll(SENSITIVE)).some((node) => range.intersectsNode(node));
}

function deleteSelectionAfterCopy(field: TextControl, text: string, copied: Promise<unknown>): Promise<void> {
  const { selectionStart, selectionEnd, value } = field;
  return copied.then(() => {
    if (document.activeElement === field && field.value === value &&
        field.selectionStart === selectionStart && field.selectionEnd === selectionEnd &&
        selectedFieldText(field) === text) {
      document.execCommand("delete");
    }
  });
}

export function TextContextMenu() {
  const { t, errorText } = useT();
  const toast = useToast();
  const [menu, setMenu] = useState<MenuState | null>(null);
  const [activeLabel, setActiveLabel] = useState("");
  const ref = useRef<HTMLDivElement>(null);
  const close = () => setMenu(null);
  useEscapeLayer(close, menu !== null);
  useOutsideClick([ref], close, menu !== null);

  useEffect(() => {
    const handleClipboard = (event: ClipboardEvent) => {
      const field = textControlOf(event.target);
      if (field && isMasked(field)) {
        event.preventDefault();
        return;
      }
      if (field && !field.matches(SENSITIVE)) return;
      if (!field && !selectionIncludesSecret()) return;
      event.preventDefault();
      const text = field ? selectedFieldText(field) : window.getSelection()?.toString();
      if (!text) return;
      const copyPreview = field ? undefined : selectedPreviewCopy(text);
      const copied = copyPreview ? copyPreview() : api.copyText(text, true);
      const done = event.type === "cut" && field && !field.readOnly && !field.disabled
        ? deleteSelectionAfterCopy(field, text, copied)
        : copied;
      void done.catch((err) => toast.error(errorText(err)));
    };
    document.addEventListener("copy", handleClipboard);
    document.addEventListener("cut", handleClipboard);
    return () => {
      document.removeEventListener("copy", handleClipboard);
      document.removeEventListener("cut", handleClipboard);
    };
  }, [errorText, toast]);

  useEffect(() => {
    // The phone keeps its own text selection bar (long press).
    if (/Android|iPhone|iPad/i.test(navigator.userAgent)) return;
    const open = (target: EventTarget | null, point?: { x: number; y: number }) => {
      if (!(target instanceof Element)) return false;
      const field = textControlOf(target);
      const host = field ?? target.closest<HTMLElement>(".selectable");
      if (!host || field?.disabled) {
        setMenu(null);
        return false;
      }
      field?.focus({ preventScroll: true });
      const rect = host.getBoundingClientRect();
      setActiveLabel("");
      setMenu({
        x: point?.x ?? rect.left,
        y: point?.y ?? rect.bottom,
        field,
        host,
        hasSelection: field ? selectedFieldText(field) !== "" : selectionIn(host) !== "",
        editable: Boolean(field && !field.readOnly),
        masked: Boolean(field && isMasked(field)),
        canUndo: Boolean(field && commandEnabled("undo")),
        keyboard: !point,
      });
      return true;
    };
    const onContextMenu = (e: MouseEvent) => {
      const point = e.clientX || e.clientY ? { x: e.clientX, y: e.clientY } : undefined;
      if (open(e.target, point)) e.preventDefault();
    };
    const onContextKey = (e: KeyboardEvent) => {
      if (e.key !== "ContextMenu" && !(e.shiftKey && e.key === "F10")) return;
      if (!open(e.target)) return;
      e.preventDefault();
      e.stopPropagation();
    };
    window.addEventListener("contextmenu", onContextMenu);
    window.addEventListener("keydown", onContextKey, true);
    return () => {
      window.removeEventListener("contextmenu", onContextMenu);
      window.removeEventListener("keydown", onContextKey, true);
    };
  }, []);

  useEffect(() => {
    if (!menu) return;
    const dismiss = () => setMenu(null);
    const onFocus = (e: FocusEvent) => {
      if (e.target instanceof Node && !menu.host.contains(e.target) && !ref.current?.contains(e.target)) dismiss();
    };
    // Keep focus in the editor. Moving it to a menu item would commit a tag,
    // a rename or a generator value before the user chose an action.
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Tab") {
        dismiss();
        return;
      }
      if (e.ctrlKey || e.metaKey || e.altKey || e.shiftKey) {
        if (e.key !== "F10" || !e.shiftKey) dismiss();
        return;
      }
      const items = Array.from(ref.current?.querySelectorAll<HTMLButtonElement>("[data-menu-command]:not(:disabled)") ?? []);
      const current = items.findIndex((button) => button.classList.contains("active"));
      let next: number;
      switch (e.key) {
        case "ArrowDown": next = (current + 1) % items.length; break;
        case "ArrowUp": next = current <= 0 ? items.length - 1 : current - 1; break;
        case "Home": next = 0; break;
        case "End": next = items.length - 1; break;
        case "Enter":
        case " ":
          (items[current] ?? items[0])?.click();
          e.preventDefault();
          e.stopPropagation();
          return;
        default: return;
      }
      setActiveLabel(items[next]?.dataset.menuCommand ?? "");
      e.preventDefault();
      e.stopPropagation();
    };
    const observer = new MutationObserver(() => {
      if (!menu.host.isConnected) dismiss();
    });
    observer.observe(document.body, { childList: true, subtree: true });
    window.addEventListener("blur", dismiss);
    window.addEventListener("resize", dismiss);
    window.addEventListener("scroll", dismiss, true);
    document.addEventListener("focusin", onFocus);
    window.addEventListener("keydown", onKey, true);
    return () => {
      observer.disconnect();
      window.removeEventListener("blur", dismiss);
      window.removeEventListener("resize", dismiss);
      window.removeEventListener("scroll", dismiss, true);
      document.removeEventListener("focusin", onFocus);
      window.removeEventListener("keydown", onKey, true);
    };
  }, [menu]);

  // Open at the pointer, kept inside the window.
  useLayoutEffect(() => {
    const el = ref.current;
    if (!menu || !el) return;
    const w = el.offsetWidth;
    const h = el.offsetHeight;
    const left = Math.max(8, Math.min(menu.x, window.innerWidth - w - 8));
    const top = menu.y + h > window.innerHeight - 8 ? Math.max(8, menu.y - h) : menu.y;
    el.style.left = `${left}px`;
    el.style.top = `${top}px`;
    if (menu.keyboard) setActiveLabel(el.querySelector<HTMLElement>("[data-menu-command]:not(:disabled)")?.dataset.menuCommand ?? "");
  }, [menu]);

  if (!menu) return null;
  const { field, host } = menu;

  const run = (action: () => void | Promise<void>) => () => {
    close();
    if (!host.isConnected) return;
    field?.focus({ preventScroll: true });
    void Promise.resolve(action()).catch((err) => toast.error(errorText(err)));
  };
  const copy = async (cut: boolean) => {
    if (field) {
      if (isMasked(field)) return;
      const text = selectedFieldText(field);
      if (!text) return;
      const copied = api.copyText(text, field.matches(SENSITIVE));
      await (cut ? deleteSelectionAfterCopy(field, text, copied) : copied);
    } else {
      const text = selectionIn(host);
      if (!text) return;
      const copyPreview = selectedPreviewCopy(text);
      if (copyPreview) await copyPreview();
      else await api.copyText(text, selectionIncludesSecret());
    }
  };
  const paste = async () => {
    if (!field) return;
    const { selectionStart, selectionEnd, value } = field;
    const text = await api.readClipboardText();
    if (!text || document.activeElement !== field || field.value !== value ||
        field.selectionStart !== selectionStart || field.selectionEnd !== selectionEnd) return;
    const valueToPaste = field instanceof HTMLInputElement ? text.replace(/[\r\n]/g, "") : text;
    if (valueToPaste) document.execCommand("insertText", false, valueToPaste);
  };
  const selectAll = () => {
    if (field) {
      field.select();
      return;
    }
    const range = document.createRange();
    range.selectNodeContents(menu.host);
    const sel = window.getSelection();
    sel?.removeAllRanges();
    sel?.addRange(range);
  };

  const item = (label: string, icon: React.ReactNode, onSelect: () => void, disabled: boolean, shortcut: string) => (
    <button type="button" role="menuitem" className={`menu-item${activeLabel === label ? " active" : ""}`} data-menu-command={label} tabIndex={-1} disabled={disabled} onClick={onSelect}>
      {icon}
      <span style={{ flex: 1 }}>{label}</span>
      <kbd className="menu-shortcut">{shortcut}</kbd>
    </button>
  );

  return createPortal(
    <div ref={ref} className="menu context-menu" role="menu" aria-label={t("textMenu.label")} onMouseDown={(e) => e.preventDefault()} data-portal-layer="">
      <span className="sr-only" role="status">{activeLabel}</span>
      {field && menu.editable && (
        <>
          {item(t("textMenu.undo"), <Undo2 aria-hidden />, run(() => void document.execCommand("undo")), !menu.canUndo, "Ctrl+Z")}
          <div className="menu-sep" role="separator" />
        </>
      )}
      {field && item(t("textMenu.cut"), <Scissors aria-hidden />, run(() => copy(true)), !menu.editable || !menu.hasSelection || menu.masked, "Ctrl+X")}
      {item(t("textMenu.copy"), <Copy aria-hidden />, run(() => copy(false)), !menu.hasSelection || menu.masked, "Ctrl+C")}
      {field && item(t("textMenu.paste"), <ClipboardPaste aria-hidden />, run(paste), !menu.editable, "Ctrl+V")}
      <div className="menu-sep" role="separator" />
      {item(t("textMenu.selectAll"), <TextSelect aria-hidden />, run(selectAll), false, "Ctrl+A")}
    </div>,
    document.body,
  );
}
