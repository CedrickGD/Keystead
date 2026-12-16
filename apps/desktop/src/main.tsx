import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { localPrefs } from "./lib/utils";
import { installTooltips } from "./lib/tooltips";
import { IN_TAURI } from "./lib/api";
import "./styles/tokens.css";
import "./styles/base.css";
import "./styles/components.css";
import "./styles/layout.css";
import "./styles/pages.css";
import "./styles/update.css";
import "./styles/import.css";
// Last: the phone layout overrides (only under <html data-layout="phone">).
import "./styles/phone.css";

// Apply the last effective theme before the first paint (settings load async).
const cachedTheme = localPrefs.get("theme");
const prefersDark = window.matchMedia?.("(prefers-color-scheme: dark)").matches ?? false;
document.documentElement.dataset.theme =
  cachedTheme === "dark" || cachedTheme === "light" ? cachedTheme : prefersDark ? "dark" : "light";

// A desktop app should not show the browser's context menu: text fields and
// selectable text get Keystead's own (components/TextContextMenu.tsx); the
// phone keeps its text selection bar there.
window.addEventListener("contextmenu", (e) => {
  const phone = /Android|iPhone|iPad/i.test(navigator.userAgent);
  if (!phone || !(e.target instanceof Element) || !e.target.closest("input, textarea, .selectable")) {
    e.preventDefault();
  }
});

// Keep WebView browser shortcuts from opening browser chrome or reloading a draft.
// Only cancel the browser's default so Keystead's own shortcuts still run.
if (IN_TAURI) {
  const browserKeys = new Set(["f", "g", "p", "r", "s", "u"]);
  window.addEventListener("keydown", (e) => {
    if (e.altKey) return;
    if (e.key === "F3" || e.key === "F5" || ((e.ctrlKey || e.metaKey) && browserKeys.has(e.key.toLowerCase()))) {
      e.preventDefault();
    }
  });
}

// No spelling squiggles: the app's own text menu has no spelling suggestions,
// and names, user names and keys are not dictionary words anyway.
document.documentElement.spellcheck = false;

// Styled tooltips instead of the operating system's for every `title`.
installTooltips();

const container = document.getElementById("root");
if (!container) throw new Error("#root element missing");

createRoot(container).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
