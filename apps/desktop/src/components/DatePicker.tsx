// Keystead's own date picker (no native <input type="date">: its calendar is
// drawn by the operating system). The value is an ISO date "YYYY-MM-DD" or
// "" (none). Day view with month/year views for far-away dates (an API key
// that expires in two years is three clicks away).
//
// Keyboard in the calendar: arrows move by day/week, PageUp/PageDown by
// month (with Shift by year), Home/End to the week's start/end, Enter picks,
// Esc closes.

import { useEffect, useId, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { CalendarDays, ChevronLeft, ChevronRight, X } from "lucide-react";
import { useT } from "../i18n";
import { useEscapeLayer, useOutsideClick } from "../lib/layers";
import { useFloating } from "../lib/floating";
import { classNames, isIsoDate } from "../lib/utils";

interface Ymd {
  y: number;
  m: number; // 0-11
  d: number;
}

const pad = (n: number, len = 2) => String(n).padStart(len, "0");
const toIso = ({ y, m, d }: Ymd) => `${pad(y, 4)}-${pad(m + 1)}-${pad(d)}`;
const daysIn = (y: number, m: number) => new Date(Date.UTC(y, m + 1, 0)).getUTCDate();

/** Parses "YYYY-MM-DD" (calendar-correct) or returns null. */
function parseIso(value: string): Ymd | null {
  if (!isIsoDate(value)) return null;
  return { y: Number(value.slice(0, 4)), m: Number(value.slice(5, 7)) - 1, d: Number(value.slice(8)) };
}

const today = (): Ymd => {
  const now = new Date();
  return { y: now.getFullYear(), m: now.getMonth(), d: now.getDate() };
};

const addDays = ({ y, m, d }: Ymd, n: number): Ymd => {
  const dt = new Date(Date.UTC(y, m, d + n));
  return { y: dt.getUTCFullYear(), m: dt.getUTCMonth(), d: dt.getUTCDate() };
};

const addMonths = ({ y, m, d }: Ymd, n: number): Ymd => {
  const total = y * 12 + m + n;
  const ny = Math.floor(total / 12);
  const nm = total - ny * 12;
  return { y: ny, m: nm, d: Math.min(d, daysIn(ny, nm)) };
};

const same = (a: Ymd | null, b: Ymd | null) => !!a && !!b && a.y === b.y && a.m === b.m && a.d === b.d;
const inBounds = (day: Ymd) => day.y >= 1000 && day.y <= 9999;

type View = "days" | "months" | "years";

export function DatePicker({
  value,
  onChange,
  id,
  ariaLabel,
  placeholder,
  invalid,
  disabled,
}: {
  value: string;
  onChange: (value: string) => void;
  id?: string;
  ariaLabel: string;
  placeholder?: string;
  invalid?: boolean;
  disabled?: boolean;
}) {
  const { t, locale, lang } = useT();
  const dialogId = useId();
  const buttonRef = useRef<HTMLButtonElement>(null);
  const popRef = useRef<HTMLDivElement>(null);
  const gridRef = useRef<HTMLDivElement>(null);
  const moveFocus = useRef(false);
  const [open, setOpen] = useState(false);
  const [view, setView] = useState<View>("days");
  const parsed = parseIso(value);
  const [focus, setFocus] = useState<Ymd>(parsed ?? today());

  useFloating(buttonRef, popRef, open, { phoneSheet: true });

  const showView = (next: View) => {
    moveFocus.current = true;
    setView(next);
  };

  const close = (refocus = true) => {
    setOpen(false);
    if (refocus) buttonRef.current?.focus();
  };
  useEscapeLayer(() => {
    if (view !== "days") showView("days");
    else close();
  }, open);
  useOutsideClick([buttonRef, popRef], () => close(false), open);

  const weekStart = lang === "de" ? 1 : 0;
  const fmt = useMemo(
    () => ({
      long: new Intl.DateTimeFormat(locale, { dateStyle: "long", timeZone: "UTC" }),
      monthYear: new Intl.DateTimeFormat(locale, { month: "long", year: "numeric", timeZone: "UTC" }),
      month: new Intl.DateTimeFormat(locale, { month: "short", timeZone: "UTC" }),
      weekday: new Intl.DateTimeFormat(locale, { weekday: "short", timeZone: "UTC" }),
      weekdayLong: new Intl.DateTimeFormat(locale, { weekday: "long", timeZone: "UTC" }),
      full: new Intl.DateTimeFormat(locale, { dateStyle: "full", timeZone: "UTC" }),
    }),
    [locale],
  );
  const utc = ({ y, m, d }: Ymd) => {
    const dt = new Date(Date.UTC(2000, m, d));
    dt.setUTCFullYear(y);
    return dt;
  };

  const openPicker = () => {
    if (disabled) return;
    setFocus(parsed ?? today());
    showView("days");
    setOpen(true);
  };

  // Focus the grid when entering it or using its keys. Month arrows keep focus.
  useEffect(() => {
    if (!open || !moveFocus.current) return;
    moveFocus.current = false;
    const target = view === "days"
      ? gridRef.current?.querySelector<HTMLElement>('[data-focus="true"]')
      : popRef.current?.querySelector<HTMLElement>(".date-cell.current");
    target?.focus({ preventScroll: true });
  }, [open, view, focus]);

  const choose = (day: Ymd) => {
    if (!inBounds(day)) return;
    onChange(toIso(day));
    close();
  };

  // 6 weeks starting on the locale's first weekday.
  const weeks = useMemo(() => {
    const first = { y: focus.y, m: focus.m, d: 1 };
    const offset = (utc(first).getUTCDay() - weekStart + 7) % 7;
    const start = addDays(first, -offset);
    return Array.from({ length: 6 }, (_, w) => Array.from({ length: 7 }, (_, i) => addDays(start, w * 7 + i)));
  }, [focus.y, focus.m, weekStart]);

  const onGridKey = (e: React.KeyboardEvent) => {
    if (e.ctrlKey || e.metaKey) return;
    let next: Ymd | null = null;
    switch (e.key) {
      case "ArrowLeft":
        next = addDays(focus, -1);
        break;
      case "ArrowRight":
        next = addDays(focus, 1);
        break;
      case "ArrowUp":
        next = addDays(focus, -7);
        break;
      case "ArrowDown":
        next = addDays(focus, 7);
        break;
      case "PageUp":
        next = addMonths(focus, e.shiftKey ? -12 : -1);
        break;
      case "PageDown":
        next = addMonths(focus, e.shiftKey ? 12 : 1);
        break;
      case "Home":
        next = addDays(focus, -((utc(focus).getUTCDay() - weekStart + 7) % 7));
        break;
      case "End":
        next = addDays(focus, 6 - ((utc(focus).getUTCDay() - weekStart + 7) % 7));
        break;
      case "Enter":
      case " ":
        e.preventDefault();
        choose(focus);
        return;
      default:
        return;
    }
    e.preventDefault();
    if (inBounds(next)) {
      moveFocus.current = true;
      setFocus(next);
    }
  };

  const now = today();
  const firstYear = 1000 + Math.floor((focus.y - 1000) / 12) * 12;
  const pageMonths = view === "days" ? 1 : view === "months" ? 12 : 144;
  const prev = addMonths(focus, -pageMonths);
  const next = addMonths(focus, pageMonths);

  return (
    <div className={classNames("date-field", invalid && "invalid", disabled && "disabled")}>
      <button
        ref={buttonRef}
        id={id}
        type="button"
        className={classNames("input date-button", invalid && "invalid", open && "open")}
        aria-haspopup="dialog"
        aria-expanded={open}
        aria-controls={open ? dialogId : undefined}
        aria-label={`${ariaLabel}: ${parsed ? fmt.full.format(utc(parsed)) : value || placeholder || t("date.pick")}`}
        aria-invalid={invalid || undefined}
        disabled={disabled}
        onClick={() => (open ? close() : openPicker())}
        onKeyDown={(e) => {
          if ((e.ctrlKey || e.metaKey) && e.key === "Enter") {
            e.preventDefault();
            return;
          }
          if (!open && e.key === "ArrowDown") {
            e.preventDefault();
            openPicker();
          }
          if (!open && (e.key === "Delete" || e.key === "Backspace") && value) {
            e.preventDefault();
            onChange("");
          }
        }}
      >
        <CalendarDays className="date-icon" aria-hidden />
        <span className={classNames("select-value", !value && "placeholder")}>
          {parsed ? fmt.long.format(utc(parsed)) : value || placeholder || t("date.pick")}
        </span>
      </button>
      {value && !disabled && (
        <button
          type="button"
          className="icon-btn sm date-clear"
          onClick={() => {
            onChange("");
            buttonRef.current?.focus();
          }}
          aria-label={t("date.clear")}
          data-tip={t("date.clear")}
        >
          <X />
        </button>
      )}
      {open &&
        createPortal(
          <div
            ref={popRef}
            id={dialogId}
            className="date-popover"
            role="dialog"
            aria-modal="false"
            aria-label={ariaLabel}
            onBlur={(e) => {
              if (e.relatedTarget && !e.currentTarget.contains(e.relatedTarget)) close(false);
            }}
            onKeyDown={(e) => {
              if ((e.ctrlKey || e.metaKey) && e.key === "Enter") {
                e.preventDefault();
                return;
              }
              if (e.key !== "Tab") return;
              const tabbable = e.currentTarget.querySelectorAll("button:not(:disabled):not([tabindex='-1'])");
              const edge = e.shiftKey ? tabbable[0] : tabbable[tabbable.length - 1];
              if (e.target === edge) close();
            }}
            data-portal-layer=""
          >
            <div className="date-head">
              <button
                type="button"
                className="icon-btn sm"
                aria-label={view === "days" ? t("date.prevMonth") : view === "months" ? t("date.prevYear") : t("date.prevYears")}
                data-tip={view === "days" ? t("date.prevMonth") : view === "months" ? t("date.prevYear") : t("date.prevYears")}
                disabled={!inBounds(prev)}
                onClick={() => setFocus(prev)}
              >
                <ChevronLeft />
              </button>
              <button
                type="button"
                className="date-title"
                aria-label={view === "days" ? t("date.chooseMonth") : view === "months" ? t("date.chooseYear") : undefined}
                onClick={() => showView(view === "days" ? "months" : view === "months" ? "years" : "days")}
              >
                {view === "days"
                  ? fmt.monthYear.format(utc({ ...focus, d: 1 }))
                  : view === "months"
                    ? focus.y
                    : `${firstYear} – ${Math.min(firstYear + 11, 9999)}`}
              </button>
              <button
                type="button"
                className="icon-btn sm"
                aria-label={view === "days" ? t("date.nextMonth") : view === "months" ? t("date.nextYear") : t("date.nextYears")}
                data-tip={view === "days" ? t("date.nextMonth") : view === "months" ? t("date.nextYear") : t("date.nextYears")}
                disabled={!inBounds(next)}
                onClick={() => setFocus(next)}
              >
                <ChevronRight />
              </button>
            </div>

            {view === "days" && (
              <div ref={gridRef} className="date-grid" role="grid" aria-label={fmt.monthYear.format(utc({ ...focus, d: 1 }))} onKeyDown={onGridKey}>
                <div className="date-row date-weekdays" role="row">
                  {weeks[0]!.map((day) => (
                    <span key={day.d} className="date-weekday" role="columnheader" aria-label={fmt.weekdayLong.format(utc(day))}>
                      {fmt.weekday.format(utc(day)).replace(/\.$/, "")}
                    </span>
                  ))}
                </div>
                {weeks.map((week, w) => (
                  <div key={w} className="date-row" role="row">
                    {week.map((day) => {
                      const outside = day.m !== focus.m;
                      const isFocus = same(day, focus);
                      return (
                        <button
                          key={toIso(day)}
                          type="button"
                          role="gridcell"
                          className={classNames(
                            "date-cell",
                            outside && "outside",
                            same(day, parsed) && "selected",
                            same(day, now) && "today",
                          )}
                          aria-selected={same(day, parsed)}
                          aria-label={fmt.full.format(utc(day))}
                          aria-current={same(day, now) ? "date" : undefined}
                          disabled={!inBounds(day)}
                          tabIndex={isFocus ? 0 : -1}
                          data-focus={isFocus}
                          onClick={() => choose(day)}
                        >
                          {day.d}
                        </button>
                      );
                    })}
                  </div>
                ))}
              </div>
            )}

            {view === "months" && (
              <div className="date-picks">
                {Array.from({ length: 12 }, (_, m) => (
                  <button
                    key={m}
                    type="button"
                    className={classNames(
                      "date-cell wide",
                      parsed && parsed.y === focus.y && parsed.m === m && "selected",
                      m === focus.m && "current",
                    )}
                    onClick={() => {
                      setFocus((f) => ({ y: f.y, m, d: Math.min(f.d, daysIn(f.y, m)) }));
                      showView("days");
                    }}
                  >
                    {fmt.month.format(utc({ y: 2000, m, d: 1 })).replace(/\.$/, "")}
                  </button>
                ))}
              </div>
            )}

            {view === "years" && (
              <div className="date-picks">
                {Array.from({ length: 12 }, (_, i) => firstYear + i).map((y) => (
                  <button
                    key={y}
                    type="button"
                    className={classNames("date-cell wide", parsed?.y === y && "selected", y === focus.y && "current")}
                    disabled={y < 1000 || y > 9999}
                    onClick={() => {
                      setFocus((f) => ({ y, m: f.m, d: Math.min(f.d, daysIn(y, f.m)) }));
                      showView("months");
                    }}
                  >
                    {y}
                  </button>
                ))}
              </div>
            )}

            <div className="date-foot">
              <button type="button" className="btn btn-ghost btn-sm" onClick={() => choose(now)}>
                {t("date.today")}
              </button>
              {value && (
                <button
                  type="button"
                  className="btn btn-ghost btn-sm"
                  onClick={() => {
                    onChange("");
                    close();
                  }}
                >
                  {t("date.clear")}
                </button>
              )}
            </div>
          </div>,
          document.body,
        )}
    </div>
  );
}
