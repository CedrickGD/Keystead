// Keystead browser dashboard (served by the desktop app on 127.0.0.1, see
// src/dashboard.rs). The item list holds no secrets; a secret is fetched only
// when the user reveals it, and copied by the app (its clipboard is cleared
// after the user's time and kept out of the clipboard history). Everything
// is built with textContent – nothing from the vault becomes HTML.

const TOKEN_KEY = "keystead-dashboard-token";
const POLL_MS = 20_000;
const REVEAL_MS = 30_000;

// --- Session token: from the link's fragment into sessionStorage -------------

/** Takes a token from the address bar's fragment (true if there was one). */
function takeToken() {
  const hash = location.hash.slice(1);
  if (!hash) return false;
  sessionStorage.setItem(TOKEN_KEY, hash);
  history.replaceState(null, "", "/");
  return true;
}
takeToken();
// A fresh link opened in this same tab only changes the fragment (no reload).
window.addEventListener("hashchange", () => {
  if (takeToken()) load();
});
const token = () => sessionStorage.getItem(TOKEN_KEY) || "";

// --- Texts ------------------------------------------------------------------

const de = {
  all: "Alle Elemente", favorites: "Favoriten", logins: "Logins", cards: "Karten", identities: "Identitäten",
  notes: "Sichere Notizen", apiKeys: "API-Schlüssel", key: "Schlüssel", keyId: "Schlüssel-ID", url: "URL", expires: "Läuft ab", expired: "abgelaufen", folders: "Ordner", search: "Suchen …", empty: "Keine Elemente", noResults: "Keine Treffer",
  select: "Wähle links ein Element aus.", username: "Benutzername", password: "Passwort", totp: "Einmalcode (2FA)",
  website: "Website", websites: "Websites", signInWith: "Anmelden mit", provider: "Anbieter", account: "Konto",
  organization: "Organisation", cardholder: "Karteninhaber", number: "Kartennummer", expiry: "Gültig bis",
  code: "Prüfnummer", brand: "Marke", notesField: "Notizen", fields: "Weitere Felder", tags: "Tags",
  folder: "Ordner", updated: "Geändert", reveal: "Anzeigen", hide: "Verbergen", copy: "Kopieren",
  copied: "Kopiert – Keystead leert die Zwischenablage automatisch", copiedPlain: "Kopiert",
  copyFailed: "Kopieren fehlgeschlagen", open: "Öffnen", yes: "Ja", no: "Nein", refresh: "Aktualisieren",
  expiredTitle: "Link abgelaufen", expiredText: "Der Tresor wurde gesperrt oder gewechselt. Öffne das Dashboard in Keystead erneut („Im Browser öffnen“).",
  lockedTitle: "Tresor gesperrt", lockedText: "Entsperre Keystead und öffne das Dashboard dort erneut.",
  offlineTitle: "Keystead nicht erreichbar", offlineText: "Läuft die Keystead-App noch? Öffne das Dashboard dort erneut.",
  noTokenTitle: "Kein Zugang", noTokenText: "Öffne das Dashboard über Keystead („Im Browser öffnen“) – nur dieser Link enthält den Schlüssel.",
  readOnly: "Nur Ansicht – bearbeiten in der Keystead-App", items: (n) => `${n} Elemente`, seconds: (s) => `${s} s`,
  types: { login: "Login", card: "Karte", identity: "Identität", note: "Notiz", apiKey: "API-Schlüssel" },
  identity: { title: "Anrede", firstName: "Vorname", lastName: "Nachname", email: "E-Mail", phone: "Telefon", company: "Firma", address1: "Adresse", address2: "Adresszusatz", postalCode: "PLZ", city: "Ort", state: "Bundesland", country: "Land", username: "Benutzername" },
};
const en = {
  all: "All items", favorites: "Favorites", logins: "Logins", cards: "Cards", identities: "Identities",
  notes: "Secure notes", apiKeys: "API keys", key: "Key", keyId: "Key ID", url: "URL", expires: "Expires", expired: "expired", folders: "Folders", search: "Search …", empty: "No items", noResults: "No matches",
  select: "Pick an item on the left.", username: "Username", password: "Password", totp: "One-time code (2FA)",
  website: "Website", websites: "Websites", signInWith: "Sign in with", provider: "Provider", account: "Account",
  organization: "Organization", cardholder: "Cardholder", number: "Card number", expiry: "Expires",
  code: "Security code", brand: "Brand", notesField: "Notes", fields: "More fields", tags: "Tags",
  folder: "Folder", updated: "Modified", reveal: "Show", hide: "Hide", copy: "Copy",
  copied: "Copied – Keystead clears the clipboard automatically", copiedPlain: "Copied",
  copyFailed: "Copy failed", open: "Open", yes: "Yes", no: "No", refresh: "Refresh",
  expiredTitle: "Link expired", expiredText: "The vault was locked or switched. Open the dashboard again in Keystead (“Open in browser”).",
  lockedTitle: "Vault locked", lockedText: "Unlock Keystead and open the dashboard there again.",
  offlineTitle: "Keystead not reachable", offlineText: "Is the Keystead app still running? Open the dashboard there again.",
  noTokenTitle: "No access", noTokenText: "Open the dashboard from Keystead (“Open in browser”) – only that link carries the key.",
  readOnly: "View only – edit in the Keystead app", items: (n) => `${n} items`, seconds: (s) => `${s} s`,
  types: { login: "Login", card: "Card", identity: "Identity", note: "Note", apiKey: "API key" },
  identity: { title: "Title", firstName: "First name", lastName: "Last name", email: "Email", phone: "Phone", company: "Company", address1: "Address", address2: "Address line 2", postalCode: "Postal code", city: "City", state: "State", country: "Country", username: "Username" },
};
const T = navigator.language?.toLowerCase().startsWith("de") ? de : en;
document.documentElement.lang = T === de ? "de" : "en";

// --- DOM helper -------------------------------------------------------------

function h(tag, props = {}, ...children) {
  const node = document.createElement(tag);
  for (const [key, value] of Object.entries(props || {})) {
    if (value === undefined || value === null || value === false) continue;
    if (key === "class") node.className = value;
    else if (key === "text") node.textContent = value;
    else if (key.startsWith("on") && typeof value === "function") node.addEventListener(key.slice(2), value);
    else node.setAttribute(key, value === true ? "" : String(value));
  }
  for (const child of children.flat(Infinity)) {
    if (child === null || child === undefined || child === false) continue;
    node.append(child instanceof Node ? child : document.createTextNode(String(child)));
  }
  return node;
}

const SVG_NS = "http://www.w3.org/2000/svg";
const ICONS = {
  eye: "M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12Z M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6Z",
  eyeOff: "M3 3l18 18 M10.6 5.1A10.8 10.8 0 0 1 12 5c6.5 0 10 7 10 7a17.6 17.6 0 0 1-3.2 4.1 M6.6 6.6A17.4 17.4 0 0 0 2 12s3.5 7 10 7a9.7 9.7 0 0 0 5.4-1.6 M9.9 9.9a3 3 0 0 0 4.2 4.2",
  copy: "M9 9h11v11H9z M5 15H4V4h11v1",
  link: "M14 4h6v6 M20 4l-9 9 M18 14v6H4V6h6",
  search: "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14Z M21 21l-5-5",
  refresh: "M20 11a8 8 0 1 0-2.3 5.7 M20 4v7h-7",
  star: "M12 3l2.8 5.9 6.2.8-4.5 4.4 1.1 6.3L12 17.3 6.4 20.4l1.1-6.3L3 9.7l6.2-.8z",
  lock: "M6 11h12v10H6z M8 11V7a4 4 0 0 1 8 0v4",
};
function icon(name, size = 16) {
  const svg = document.createElementNS(SVG_NS, "svg");
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("width", String(size));
  svg.setAttribute("height", String(size));
  svg.setAttribute("aria-hidden", "true");
  svg.setAttribute("class", "icon");
  const path = document.createElementNS(SVG_NS, "path");
  path.setAttribute("d", ICONS[name]);
  svg.append(path);
  return svg;
}

function toast(text, error = false) {
  const node = h("div", { class: `toast${error ? " error" : ""}`, text });
  document.getElementById("toasts").append(node);
  setTimeout(() => node.remove(), 3200);
}

// --- API --------------------------------------------------------------------

class ApiError extends Error {
  constructor(code, status) {
    super(code);
    this.code = code;
    this.status = status;
  }
}

async function api(method, path, body) {
  let res;
  try {
    res = await fetch(path, {
      method,
      headers: { Authorization: `Bearer ${token()}`, ...(body ? { "Content-Type": "application/json" } : {}) },
      body: body ? JSON.stringify(body) : undefined,
      cache: "no-store",
      credentials: "omit",
    });
  } catch {
    throw new ApiError("offline", 0);
  }
  const data = await res.json().catch(() => null);
  if (!res.ok) throw new ApiError(data?.error || "error", res.status);
  return data;
}

// --- State ------------------------------------------------------------------

const state = {
  vault: null,
  filter: { kind: "all" },
  query: "",
  selectedId: null,
  revealed: new Map(), // field key → value (current item only)
  totpTimer: null,
};

const app = document.getElementById("app");

function fatal(title, text) {
  clearInterval(state.totpTimer);
  sessionStorage.removeItem(TOKEN_KEY);
  state.vault = null;
  app.replaceChildren(
    h("div", { class: "fatal" },
      h("img", { src: "/icon.svg", alt: "", width: 56, height: 56 }),
      h("h1", { text: title }),
      h("p", { text: text })),
  );
}

function handleError(err) {
  if (!(err instanceof ApiError)) throw err;
  if (err.code === "expired" || err.code === "unauthorized") fatal(T.expiredTitle, T.expiredText);
  else if (err.status === 423 || err.code.startsWith("locked")) fatal(T.lockedTitle, T.lockedText);
  else if (err.code === "offline") fatal(T.offlineTitle, T.offlineText);
  else toast(err.code, true);
}

async function load() {
  try {
    state.vault = await api("GET", "/api/vault");
    render();
  } catch (err) {
    handleError(err);
  }
}

// --- Filtering ----------------------------------------------------------------

function live() {
  return (state.vault?.items ?? []).filter((i) => i.deletedAt === null);
}

function subtitle(item) {
  if (item.type === "login") return item.login?.username || item.login?.sso?.account || hostOf(item.login?.uris?.[0]?.uri) || "";
  if (item.type === "card") return [item.card?.brand, item.card?.number].filter(Boolean).join(" ");
  if (item.type === "identity") return [item.identity?.firstName, item.identity?.lastName].filter(Boolean).join(" ") || item.identity?.email || "";
  if (item.type === "apiKey") return item.apiKey?.keyId || hostOf(item.apiKey?.url) || "";
  return "";
}

function hostOf(uri) {
  const url = webUrl(uri);
  return url ? url.hostname.replace(/^www\./, "") : "";
}

/** Only http(s) links are links. */
function webUrl(uri) {
  if (!uri || typeof uri !== "string") return null;
  const raw = uri.trim();
  try {
    const url = new URL(/^[a-z][a-z0-9+.-]*:\/\//i.test(raw) ? raw : `https://${raw}`);
    return url.protocol === "http:" || url.protocol === "https:" ? url : null;
  } catch {
    return null;
  }
}

function matches(item, terms) {
  if (!terms.length) return true;
  const hay = [
    item.name, item.notes, ...item.tags,
    item.login?.username, ...(item.login?.uris ?? []).map((u) => u.uri),
    item.login?.sso?.provider, item.login?.sso?.account, item.login?.sso?.organization,
    item.card?.brand, item.card?.cardholderName,
    ...Object.values(item.identity ?? {}),
    item.apiKey?.keyId, item.apiKey?.url,
  ].filter(Boolean).join("\n").toLowerCase();
  return terms.every((t) => hay.includes(t));
}

function inFilter(item) {
  const f = state.filter;
  if (f.kind === "favorites") return item.favorite;
  if (f.kind === "type") return item.type === f.type;
  if (f.kind === "folder") return item.folderId === f.id;
  return true;
}

function visible() {
  const terms = state.query.toLowerCase().split(/\s+/).filter(Boolean);
  return live()
    .filter(inFilter)
    .filter((i) => matches(i, terms))
    .sort((a, b) => a.name.localeCompare(b.name, undefined, { sensitivity: "base" }));
}

// --- Rendering ----------------------------------------------------------------

function render() {
  if (!state.vault) return;
  const searchInput = document.querySelector(".search input");
  const hadFocus = searchInput && document.activeElement === searchInput;
  app.replaceChildren(header(), h("div", { class: "main" }, sidebar(), list(), detail()));
  if (hadFocus) {
    const input = document.querySelector(".search input");
    input.focus();
    input.setSelectionRange(input.value.length, input.value.length);
  }
}

function header() {
  const input = h("input", {
    type: "search", placeholder: T.search, value: state.query, "aria-label": T.search, spellcheck: "false", autocomplete: "off",
    oninput: (e) => { state.query = e.target.value; render(); },
  });
  return h("header", { class: "top" },
    h("div", { class: "brand" }, h("img", { src: "/icon.svg", alt: "", width: 28, height: 28 }),
      h("div", {}, h("div", { class: "brand-name", text: "Keystead" }), h("div", { class: "brand-vault" }, icon("lock", 12), state.vault.name))),
    h("label", { class: "search" }, icon("search"), input),
    h("span", { class: "ro", text: T.readOnly }),
    h("button", { class: "icon-btn", type: "button", title: T.refresh, "aria-label": T.refresh, onclick: load }, icon("refresh")),
  );
}

function sidebar() {
  const items = live();
  const count = (fn) => items.filter(fn).length;
  const entry = (label, filter, n) => {
    const active = JSON.stringify(state.filter) === JSON.stringify(filter);
    return h("button", { type: "button", class: `nav${active ? " active" : ""}`, "aria-current": active ? "true" : null,
      onclick: () => { state.filter = filter; render(); } }, h("span", { class: "nav-label", text: label }), h("span", { class: "nav-count", text: n }));
  };
  const folders = state.vault.folders ?? [];
  return h("nav", { class: "side" },
    entry(T.all, { kind: "all" }, items.length),
    entry(T.favorites, { kind: "favorites" }, count((i) => i.favorite)),
    h("div", { class: "side-label", text: "" }),
    entry(T.logins, { kind: "type", type: "login" }, count((i) => i.type === "login")),
    entry(T.cards, { kind: "type", type: "card" }, count((i) => i.type === "card")),
    entry(T.identities, { kind: "type", type: "identity" }, count((i) => i.type === "identity")),
    entry(T.notes, { kind: "type", type: "note" }, count((i) => i.type === "note")),
    entry(T.apiKeys, { kind: "type", type: "apiKey" }, count((i) => i.type === "apiKey")),
    folders.length ? h("div", { class: "side-label", text: T.folders }) : null,
    folders.map((f) => entry(f.name, { kind: "folder", id: f.id }, count((i) => i.folderId === f.id))),
  );
}

const HUES = [214, 262, 330, 20, 145, 188, 282, 350, 38, 168, 236, 4];
function avatar(item, size = "") {
  let hash = 0;
  for (const ch of item.name) hash = (hash * 31 + ch.codePointAt(0)) | 0;
  const letter = (item.name.trim()[0] || "?").toUpperCase();
  const node = h("div", { class: `avatar ${size}`, "aria-hidden": "true", text: letter });
  // CSSOM, not a style attribute: the CSP allows no inline styles.
  node.style.setProperty("--h", String(HUES[Math.abs(hash) % HUES.length]));
  return node;
}

function list() {
  const items = visible();
  const body = items.length
    ? h("div", { class: "rows", role: "listbox" }, items.map((item) =>
        h("button", {
          type: "button", role: "option", class: `row${item.id === state.selectedId ? " selected" : ""}`,
          "aria-selected": item.id === state.selectedId ? "true" : "false",
          onclick: () => select(item.id),
        },
        avatar(item),
        h("span", { class: "row-text" },
          h("span", { class: "row-name", text: item.name || "—" }),
          h("span", { class: "row-sub", text: subtitle(item) || T.types[item.type] })),
        item.favorite ? h("span", { class: "row-star" }, icon("star", 14)) : null)))
    : h("div", { class: "list-empty", text: state.query ? T.noResults : T.empty });
  return h("section", { class: "list" }, h("div", { class: "list-head", text: T.items(items.length) }), body);
}

function select(id) {
  if (state.selectedId === id) return;
  state.selectedId = id;
  state.revealed.clear();
  render();
}

// --- Detail -------------------------------------------------------------------

function detail() {
  clearInterval(state.totpTimer);
  const item = live().find((i) => i.id === state.selectedId);
  if (!item) return h("section", { class: "detail empty" }, h("p", { text: T.select }));
  const folder = (state.vault.folders ?? []).find((f) => f.id === item.folderId);
  const sections = [];

  if (item.login) {
    const l = item.login;
    const rows = [];
    if (l.username) rows.push(plainRow(T.username, l.username));
    if (l.hasPassword) rows.push(secretRow(item, T.password, "password", { mono: true }));
    if (l.hasTotp) rows.push(totpRow(item));
    if (rows.length) sections.push(section(T.types.login, rows));
    if (l.sso) {
      sections.push(section(T.signInWith, [
        plainRow(T.provider, l.sso.provider),
        l.sso.account ? plainRow(T.account, l.sso.account) : null,
        l.sso.organization ? plainRow(T.organization, l.sso.organization) : null,
      ]));
    }
    const uris = l.uris.filter((u) => u.uri.trim());
    if (uris.length) sections.push(section(uris.length === 1 ? T.website : T.websites, uris.map((u) => linkRow(u.uri))));
  }
  if (item.card) {
    const c = item.card;
    sections.push(section(T.types.card, [
      c.cardholderName ? plainRow(T.cardholder, c.cardholderName) : null,
      c.hasNumber ? secretRow(item, T.number, "cardNumber", { mono: true, masked: c.number }) : null,
      c.brand ? plainRow(T.brand, c.brand) : null,
      c.expMonth || c.expYear ? plainRow(T.expiry, `${c.expMonth || "––"} / ${c.expYear || "––––"}`) : null,
      c.hasCode ? secretRow(item, T.code, "cardCode", { mono: true }) : null,
    ]));
  }
  if (item.identity) {
    const rows = Object.entries(T.identity)
      .filter(([key]) => item.identity[key])
      .map(([key, label]) => plainRow(label, item.identity[key]));
    if (rows.length) sections.push(section(T.types.identity, rows));
  }
  if (item.apiKey) {
    const a = item.apiKey;
    const rows = [
      a.hasKey ? secretRow(item, T.key, "apiKey", { mono: true }) : null,
      a.keyId ? plainRow(T.keyId, a.keyId) : null,
      a.expires ? expiryRow(a.expires) : null,
    ].filter(Boolean);
    if (rows.length) sections.push(section(T.types.apiKey, rows));
    if (a.url.trim()) sections.push(section(T.url, [linkRow(a.url)]));
  }
  if (item.hasNotes) {
    // A secure note's text is a secret; other notes are in the list already.
    sections.push(section(T.notesField, [
      item.type === "note" || !item.notes ? secretRow(item, "", "notes", { multiline: true }) : plainRow("", item.notes, { multiline: true }),
    ]));
  }
  if (item.fields.length) {
    sections.push(section(T.fields, item.fields.map((f, index) =>
      f.kind === "hidden"
        ? (f.hasValue ? secretRow(item, f.name, { custom: index }) : plainRow(f.name, ""))
        : plainRow(f.name, f.kind === "boolean" ? (f.value === "true" ? T.yes : T.no) : f.value))));
  }

  const meta = h("div", { class: "meta" },
    folder ? h("span", {}, `${T.folder}: ${folder.name}`) : null,
    item.tags.length ? h("span", {}, `${T.tags}: ${item.tags.join(", ")}`) : null,
    h("span", {}, `${T.updated}: ${new Date(item.updatedAt).toLocaleString()}`));

  return h("section", { class: "detail" },
    h("div", { class: "detail-head" }, avatar(item, "lg"),
      h("div", {}, h("h1", { text: item.name || "—" }), h("div", { class: "detail-type", text: T.types[item.type] }))),
    sections, meta);
}

function section(title, rows) {
  return h("div", { class: "section" }, title ? h("h2", { text: title }) : null, h("div", { class: "card" }, rows));
}

function fieldRow(label, value, actions, { mono = false, multiline = false } = {}) {
  return h("div", { class: "field" },
    h("div", { class: "field-main" },
      label ? h("div", { class: "field-label", text: label }) : null,
      h("div", { class: `field-value${mono ? " mono" : ""}${multiline ? " multiline" : ""}` }, value)),
    h("div", { class: "field-actions" }, actions));
}

function actionButton(name, label, onclick) {
  return h("button", { type: "button", class: "icon-btn", title: label, "aria-label": label, onclick }, icon(name));
}

function plainRow(label, value, options) {
  return fieldRow(label, value || "—", value ? [actionButton("copy", T.copy, () => copyPlain(value))] : [], options);
}

/** An API key's expiry ("YYYY-MM-DD"), shown as a local date; red once the day is over. */
function expiryRow(expires) {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(expires);
  if (!m) return plainRow(T.expires, expires);
  const date = new Date(0);
  date.setFullYear(Number(m[1]), Number(m[2]) - 1, Number(m[3]));
  date.setHours(0, 0, 0, 0);
  const now = new Date();
  const pad = (n) => String(n).padStart(2, "0");
  const today = `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;
  const expired = expires < today;
  const text = date.toLocaleDateString(navigator.language) + (expired ? ` · ${T.expired}` : "");
  return fieldRow(T.expires, h("span", { class: expired ? "expired" : "", text }), []);
}

function linkRow(uri) {
  const url = webUrl(uri);
  const value = url ? h("a", { href: url.href, target: "_blank", rel: "noopener noreferrer", text: uri }) : uri;
  return fieldRow("", value, [
    url ? h("a", { class: "icon-btn", href: url.href, target: "_blank", rel: "noopener noreferrer", title: T.open, "aria-label": T.open }, icon("link")) : null,
    actionButton("copy", T.copy, () => copyPlain(uri)),
  ]);
}

function fieldKey(item, field) {
  return `${item.id}:${JSON.stringify(field)}`;
}

function secretRow(item, label, field, { mono = false, multiline = false, masked = "" } = {}) {
  const key = fieldKey(item, field);
  const shown = state.revealed.get(key);
  const value = shown !== undefined ? shown : masked || "••••••••••••";
  const toggle = actionButton(shown !== undefined ? "eyeOff" : "eye", shown !== undefined ? T.hide : T.reveal, async () => {
    if (state.revealed.has(key)) {
      state.revealed.delete(key);
      render();
      return;
    }
    try {
      const { value } = await api("POST", "/api/reveal", { itemId: item.id, field });
      state.revealed.set(key, value);
      render();
      setTimeout(() => {
        if (state.revealed.get(key) === value) {
          state.revealed.delete(key);
          render();
        }
      }, REVEAL_MS);
    } catch (err) {
      handleError(err);
    }
  });
  return fieldRow(label, value, [toggle, actionButton("copy", T.copy, () => copySecret(item, field))], {
    mono: mono && shown !== undefined, multiline: multiline && shown !== undefined,
  });
}

function totpRow(item) {
  const code = h("span", { class: "totp-code", text: "••• •••" });
  const left = h("span", { class: "totp-left" });
  // One request per code; the seconds count down here.
  let remaining = 0;
  const fetchCode = async () => {
    try {
      const totp = await api("POST", "/api/totp", { itemId: item.id });
      const c = String(totp.code ?? "");
      code.textContent = c.length === 6 ? `${c.slice(0, 3)} ${c.slice(3)}` : c;
      remaining = Number(totp.remaining) || 30;
      left.textContent = T.seconds(remaining);
    } catch (err) {
      clearInterval(state.totpTimer);
      handleError(err);
    }
  };
  fetchCode();
  state.totpTimer = setInterval(() => {
    remaining -= 1;
    if (remaining <= 0) fetchCode();
    else left.textContent = T.seconds(remaining);
  }, 1000);
  return fieldRow(T.totp, h("span", { class: "totp" }, code, left), [actionButton("copy", T.copy, () => copySecret(item, "totpCode"))]);
}

async function copySecret(item, field) {
  try {
    await api("POST", "/api/copy", { itemId: item.id, field });
    toast(T.copied);
  } catch (err) {
    if (err instanceof ApiError && err.status !== 401 && err.status !== 423 && err.status !== 0) toast(T.copyFailed, true);
    else handleError(err);
  }
}

async function copyPlain(text) {
  try {
    await navigator.clipboard.writeText(text);
    toast(T.copiedPlain);
  } catch {
    toast(T.copyFailed, true);
  }
}

// --- Start --------------------------------------------------------------------

if (token()) load();
else fatal(T.noTokenTitle, T.noTokenText);
setInterval(() => {
  if (state.vault && document.visibilityState === "visible") load();
}, POLL_MS);
document.addEventListener("visibilitychange", () => {
  if (document.visibilityState === "visible" && state.vault) load();
});
