// Themed hints from data-tip. Controls provide their own accessible names.

const SHOW_DELAY = 450;
/** Moving straight from one tooltip to the next shows it at once. */
const WARM_MS = 600;
const EDGE = 8;
const GAP = 8;

let bubble: HTMLDivElement | null = null;
let current: HTMLElement | null = null;
let showTimer = 0;
let warmUntil = 0;
let keyboard = false;

function ensureBubble(): HTMLDivElement {
  if (bubble && bubble.isConnected) return bubble;
  bubble = document.createElement("div");
  bubble.className = "tooltip";
  bubble.setAttribute("role", "tooltip");
  bubble.setAttribute("aria-hidden", "true");
  bubble.hidden = true;
  document.body.appendChild(bubble);
  return bubble;
}

function textOf(el: HTMLElement): string {
  return el.dataset.tip?.trim() ?? "";
}

function place(el: HTMLElement, tip: HTMLDivElement): void {
  const r = el.getBoundingClientRect();
  const w = tip.offsetWidth;
  const h = tip.offsetHeight;
  let top = r.top - GAP - h;
  let side = "top";
  if (top < EDGE) {
    top = r.bottom + GAP;
    side = "bottom";
  }
  let left = r.left + r.width / 2 - w / 2;
  left = Math.max(EDGE, Math.min(left, window.innerWidth - EDGE - w));
  tip.style.top = `${Math.round(top)}px`;
  tip.style.left = `${Math.round(left)}px`;
  tip.dataset.side = side;
}

function show(el: HTMLElement): void {
  const text = textOf(el);
  if (!text || !el.isConnected) return;
  const tip = ensureBubble();
  tip.textContent = text;
  tip.hidden = false;
  tip.classList.remove("visible");
  place(el, tip);
  // Next frame: fade in from the placed position.
  requestAnimationFrame(() => {
    if (current === el && !tip.hidden) tip.classList.add("visible");
  });
}

function leave(): void {
  window.clearTimeout(showTimer);
  observer.disconnect();
  current = null;
  if (bubble && !bubble.hidden) {
    bubble.hidden = true;
    bubble.classList.remove("visible");
    warmUntil = Date.now() + WARM_MS;
  }
}

const observer = new MutationObserver(() => {
  if (!current?.isConnected || !textOf(current)) {
    leave();
    return;
  }
  const next = textOf(current);
  if (bubble && !bubble.hidden && bubble.textContent !== next) {
    bubble.textContent = next;
    place(current, bubble);
  }
});

function enter(el: HTMLElement, viaKeyboard: boolean): void {
  if (current === el) {
    if (!viaKeyboard) keyboard = false;
    return;
  }
  leave();
  current = el;
  keyboard = viaKeyboard;
  observer.observe(el, { attributes: true, attributeFilter: ["data-tip"] });
  observer.observe(document.body, { childList: true, subtree: true });
  const delay = Date.now() < warmUntil ? 0 : SHOW_DELAY;
  showTimer = window.setTimeout(() => {
    if (current === el) show(el);
  }, delay);
}

function tipTarget(node: EventTarget | null): HTMLElement | null {
  return node instanceof Element ? node.closest<HTMLElement>("[data-tip]") : null;
}

let installed = false;

export function installTooltips(): void {
  if (installed) return;
  installed = true;

  document.addEventListener(
    "pointerover",
    (e) => {
      if (e.pointerType === "touch") return;
      const el = tipTarget(e.target);
      if (el) enter(el, false);
      else if (current && !current.contains(e.target as Node)) leave();
    },
    true,
  );
  document.addEventListener(
    "pointerout",
    (e) => {
      if (!current) return;
      const to = e.relatedTarget as Node | null;
      if (to && current.contains(to)) return;
      if (!to || !tipTarget(to)) leave();
    },
    true,
  );
  document.addEventListener(
    "focusin",
    (e) => {
      const el = tipTarget(e.target);
      if (!el || !(e.target as HTMLElement).matches?.(":focus-visible")) return;
      enter(el, true);
    },
    true,
  );
  document.addEventListener(
    "focusout",
    () => {
      if (current && keyboard) leave();
    },
    true,
  );
  // Dismiss on interaction, including keyboard navigation and scrolling.
  for (const type of ["pointerdown", "keydown", "wheel"] as const) {
    document.addEventListener(type, leave, true);
  }
  window.addEventListener("scroll", leave, true);
  window.addEventListener("blur", leave);
}
