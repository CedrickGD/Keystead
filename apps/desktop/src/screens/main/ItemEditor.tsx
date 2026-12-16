import { useEffect, useId, useRef, useState, type KeyboardEvent as ReactKeyboardEvent, type ReactNode } from "react";
import { flushSync } from "react-dom";
import { Eye, EyeOff, Folder as FolderIcon, KeyRound, Plus, Settings2, ShieldAlert, ShieldCheck, Star, Tag, Trash2, WandSparkles, X } from "lucide-react";
import type { ApiKeyData, CardData, CustomField, FieldKind, IdentityData, LoginData, SsoData, UriMatch, VaultItem } from "../../lib/types";
import { SSO_PROVIDERS, ssoProvider } from "../../lib/sso";
import { ProviderLogo } from "../../components/ProviderLogo";
import { api } from "../../lib/api";
import { CARD_BRANDS, classNames, detectCardBrand, hostOf } from "../../lib/utils";
import { useT } from "../../i18n";
import { usePwnedErrorText } from "../../state/breaches";
import { Avatar } from "../../components/Avatar";
import { iconHost } from "../../lib/icons";
import { Button, Checkbox, Field, PasswordInput, Select, Switch } from "../../components/Controls";
import { useConfirm } from "../../components/Confirm";
import { GeneratorPopover } from "../../components/GeneratorPopover";
import { DatePicker } from "../../components/DatePicker";
import { Suggestions } from "../../components/Suggestions";
import { StrengthMeter } from "../../components/StrengthMeter";
import { TYPE_ICONS } from "./ItemList";
import type { Folder } from "../../lib/types";

/** "accounts.google.com" → "Google" */
function nameFromUri(uri: string): string {
  const host = hostOf(uri);
  if (!host) return "";
  if (/^[\d.]+$/.test(host) || !host.includes(".")) return host;
  const parts = host.split(".");
  const label = parts.length >= 2 ? parts[parts.length - 2] ?? host : host;
  return label.charAt(0).toUpperCase() + label.slice(1);
}

function EditSection({ title, children, aside }: { title: string; children: ReactNode; aside?: ReactNode }) {
  return (
    <section className="detail-section">
      <div className="section-label">
        <span>{title}</span>
        {aside && <span style={{ marginLeft: "auto" }}>{aside}</span>}
      </div>
      <div className="card form-card">{children}</div>
    </section>
  );
}

function TextField({
  label,
  value,
  onChange,
  placeholder,
  mono,
  type = "text",
  autoFocus,
  onBlur,
  inputMode,
  sensitive,
}: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  placeholder?: string;
  mono?: boolean;
  type?: string;
  autoFocus?: boolean;
  onBlur?: () => void;
  inputMode?: "text" | "numeric" | "email" | "tel" | "url";
  sensitive?: boolean;
}) {
  const id = useId();
  return (
    <Field label={label} htmlFor={id}>
      <input
        id={id}
        className={`input ${mono ? "mono" : ""}`}
        type={type}
        value={value}
        placeholder={placeholder}
        onChange={(e) => onChange(e.target.value)}
        onBlur={onBlur}
        autoFocus={autoFocus}
        autoComplete="off"
        spellCheck={false}
        inputMode={inputMode}
        data-sensitive={sensitive ? "" : undefined}
      />
    </Field>
  );
}

// ---------------------------------------------------------------------------
// Login
// ---------------------------------------------------------------------------

type LeakResult = { kind: "count"; count: number } | { kind: "error"; text: string };

/**
 * "Auf Leaks prüfen" under the strength meter: `check_pwned_password` with
 * the typed password (hashed in the backend; only the SHA-1 prefix leaves
 * the app, see "Leaked-password check" in docs/ARCHITECTURE.md). The answer
 * belongs to the password it was asked for, so any change clears it.
 */
function LeakCheck({ password }: { password: string }) {
  const { t, tp, locale } = useT();
  const pwnedErrorText = usePwnedErrorText();
  const [checking, setChecking] = useState(false);
  const [last, setLast] = useState<{ password: string; result: LeakResult } | null>(null);
  const result = last && last.password === password ? last.result : null;

  const check = async () => {
    const checked = password;
    setChecking(true);
    try {
      const count = await api.checkPwnedPassword(checked);
      setLast({ password: checked, result: { kind: "count", count } });
    } catch (err) {
      setLast({ password: checked, result: { kind: "error", text: pwnedErrorText(err) } });
    } finally {
      setChecking(false);
    }
  };

  return (
    <div className="pwned-check">
      <button type="button" className="link-btn" onClick={() => void check()} disabled={checking || !password}>
        {checking ? <span className="spinner" aria-hidden /> : <ShieldCheck size={14} />}
        {t("pwned.checkPassword")}
      </button>
      {result?.kind === "count" &&
        (result.count > 0 ? (
          <span className="pwned-result danger" role="status">
            <ShieldAlert aria-hidden />
            {tp("pwned.editorFound", result.count, { n: new Intl.NumberFormat(locale).format(result.count) })}
          </span>
        ) : (
          <span className="pwned-result ok" role="status">
            <ShieldCheck aria-hidden />
            {t("pwned.editorNotFound")}
          </span>
        ))}
      {result?.kind === "error" && (
        <span className="pwned-result error" role="alert">
          {result.text}
        </span>
      )}
    </div>
  );
}

function PasswordField({ value, onChange }: { value: string; onChange: (value: string) => void }) {
  const { t } = useT();
  const id = useId();
  const [genOpen, setGenOpen] = useState(false);
  const anchorRef = useRef<HTMLButtonElement>(null);
  return (
    <Field
      label={t("field.password")}
      htmlFor={id}
      aside={
        <button
          ref={anchorRef}
          type="button"
          className="link-btn"
          onClick={() => setGenOpen((o) => !o)}
          aria-expanded={genOpen}
          aria-haspopup="dialog"
          data-tip={t("generator.generate")}
        >
          <WandSparkles size={14} />
          {t("generator.generateShort")}
        </button>
      }
    >
      <div className="popover-anchor">
        <PasswordInput id={id} value={value} onChange={onChange} />
        {genOpen && (
          <GeneratorPopover anchorRef={anchorRef} onClose={() => setGenOpen(false)} onUse={(pw) => onChange(pw)} />
        )}
      </div>
      <StrengthMeter password={value} />
      <LeakCheck password={value} />
    </Field>
  );
}

function LoginFields({
  login,
  onChange,
  onUriBlur,
}: {
  login: LoginData;
  onChange: (patch: Partial<LoginData>) => void;
  onUriBlur: (uri: string) => void;
}) {
  const { t } = useT();
  const [advanced, setAdvanced] = useState(() => login.uris.some((u) => u.match !== "domain"));
  const matchOptions: { value: UriMatch; label: string }[] = [
    { value: "domain", label: t("match.domain") },
    { value: "host", label: t("match.host") },
    { value: "startsWith", label: t("match.startsWith") },
    { value: "exact", label: t("match.exact") },
    { value: "never", label: t("match.never") },
  ];
  const setUri = (idx: number, patch: Partial<LoginData["uris"][number]>) =>
    onChange({ uris: login.uris.map((u, i) => (i === idx ? { ...u, ...patch } : u)) });

  return (
    <>
      <EditSection title={t("item.credentials")}>
        <TextField label={t("field.username")} value={login.username} onChange={(username) => onChange({ username })} />
        <PasswordField value={login.password} onChange={(password) => onChange({ password })} />
        <TextField
          label={t("field.totpKey")}
          value={login.totp}
          onChange={(totp) => onChange({ totp })}
          placeholder={t("field.totpPlaceholder")}
          mono
          sensitive
        />
      </EditSection>

      <SsoFields sso={login.sso ?? null} onChange={(sso) => onChange({ sso })} />

      <EditSection
        title={t("field.websites")}
        aside={
          <button type="button" className="link-btn" onClick={() => setAdvanced((a) => !a)} aria-expanded={advanced}>
            <Settings2 size={14} />
            {advanced ? t("item.hideMatching") : t("item.showMatching")}
          </button>
        }
      >
        {login.uris.length === 0 && <div className="field-hint">{t("item.noWebsites")}</div>}
        {login.uris.map((u, idx) => (
          <div key={idx} className={`uri-row ${advanced ? "advanced" : ""}`}>
            <input
              className="input"
              value={u.uri}
              placeholder="https://example.com"
              aria-label={t("field.websiteN", { n: idx + 1 })}
              onChange={(e) => setUri(idx, { uri: e.target.value })}
              onBlur={(e) => onUriBlur(e.target.value)}
              spellCheck={false}
              autoComplete="off"
              inputMode="url"
            />
            {advanced && (
              <Select
                value={u.match}
                onChange={(match) => setUri(idx, { match })}
                options={matchOptions}
                ariaLabel={t("item.matchType")}
              />
            )}
            <button
              type="button"
              className="icon-btn danger"
              onClick={() => onChange({ uris: login.uris.filter((_, i) => i !== idx) })}
              aria-label={t("item.removeWebsite")}
              data-tip={t("item.removeWebsite")}
            >
              <X />
            </button>
          </div>
        ))}
        {advanced && <div className="field-hint">{t("item.matchingHint")}</div>}
        <div>
          <button
            type="button"
            className="btn btn-ghost btn-sm add-btn"
            onClick={() => onChange({ uris: [...login.uris, { uri: "", match: "domain" }] })}
          >
            <Plus />
            {t("item.addWebsite")}
          </button>
        </div>
      </EditSection>
    </>
  );
}

/**
 * "Anmelden mit": a password (no single sign-on) or a provider – the known
 * ones as logo chips, "Andere" for free text (a company IdP).
 */
function SsoFields({ sso, onChange }: { sso: SsoData | null; onChange: (sso: SsoData | null) => void }) {
  const { t } = useT();
  const providerId = useId();
  const value = sso ?? { provider: "", account: "", organization: "" };
  const known = sso ? ssoProvider(sso.provider) : null;
  // A provider the app has no chip for – or "Andere" just picked (still empty).
  const [other, setOther] = useState(() => sso !== null && !known);
  const otherOn = sso !== null && (other || !known);
  const patch = (p: Partial<SsoData>) => onChange({ ...value, ...p });
  const pick = (provider: string | null) => {
    setOther(false);
    onChange(provider === null ? null : { ...value, provider });
  };
  return (
    <EditSection title={t("sso.title")}>
      <div className="sso-picker" role="group" aria-label={t("sso.title")}>
        <button type="button" className="sso-choice" aria-pressed={sso === null} onClick={() => pick(null)}>
          <KeyRound />
          {t("sso.password")}
        </button>
        {SSO_PROVIDERS.map((p) => (
          <button
            key={p.name}
            type="button"
            className="sso-choice"
            aria-pressed={!otherOn && known?.name === p.name}
            onClick={() => pick(p.name)}
          >
            <ProviderLogo provider={p.name} />
            {p.name}
          </button>
        ))}
        <button
          type="button"
          className="sso-choice"
          aria-pressed={otherOn}
          onClick={() => {
            setOther(true);
            onChange({ ...value, provider: known ? "" : value.provider });
          }}
        >
          <Plus />
          {t("sso.other")}
        </button>
      </div>
      {sso === null && <div className="field-hint">{t("sso.offHint")}</div>}
      {sso !== null && (
        <>
          {otherOn && (
            <Field label={t("sso.provider")} htmlFor={providerId}>
              <input
                id={providerId}
                className="input"
                value={value.provider}
                onChange={(e) => patch({ provider: e.target.value })}
                placeholder={t("sso.providerPlaceholder")}
                maxLength={200}
                autoComplete="off"
                autoFocus
              />
            </Field>
          )}
          <TextField
            label={t("sso.account")}
            value={value.account}
            onChange={(account) => patch({ account })}
            placeholder={t("sso.accountPlaceholder")}
            inputMode="email"
          />
          <TextField
            label={t("sso.organization")}
            value={value.organization}
            onChange={(organization) => patch({ organization })}
            placeholder={t("sso.organizationPlaceholder")}
          />
          <div className="field-hint">{t("sso.hint")}</div>
        </>
      )}
    </EditSection>
  );
}

// ---------------------------------------------------------------------------
// Card
// ---------------------------------------------------------------------------

function CardFields({ card, onChange }: { card: CardData; onChange: (patch: Partial<CardData>) => void }) {
  const { t } = useT();
  const codeId = useId();
  const monthId = useId();
  const brandOptions = [
    { value: "", label: t("field.brandNone") },
    ...CARD_BRANDS.map((b) => ({ value: b, label: b })),
    ...(card.brand && !CARD_BRANDS.includes(card.brand) ? [{ value: card.brand, label: card.brand }] : []),
  ];
  const months = [
    { value: "", label: t("field.month") },
    ...Array.from({ length: 12 }, (_, i) => {
      const m = String(i + 1).padStart(2, "0");
      return { value: m, label: m };
    }),
  ];
  return (
    <EditSection title={t("item.cardDetails")}>
      <TextField label={t("field.cardholder")} value={card.cardholderName} onChange={(cardholderName) => onChange({ cardholderName })} />
      <TextField
        label={t("field.cardNumber")}
        value={card.number}
        sensitive
        mono
        inputMode="numeric"
        placeholder="1234 5678 9012 3456"
        onChange={(number) => {
          const detected = detectCardBrand(number);
          const previousDetected = detectCardBrand(card.number);
          // Auto-fill the brand unless the user picked a different one by hand.
          const brand = !card.brand || card.brand === previousDetected ? detected || card.brand : card.brand;
          onChange({ number, brand });
        }}
      />
      <div className="form-grid-2">
        <Field label={t("field.brand")}>
          <Select value={card.brand} onChange={(brand) => onChange({ brand })} options={brandOptions} ariaLabel={t("field.brand")} />
        </Field>
        <Field label={t("field.expiry")} htmlFor={monthId}>
          <div className="expiry-row">
            <Select id={monthId} value={card.expMonth} onChange={(expMonth) => onChange({ expMonth })} options={months} ariaLabel={t("field.month")} />
            <input
              className="input mono"
              value={card.expYear}
              placeholder={t("field.yearPlaceholder")}
              inputMode="numeric"
              maxLength={4}
              aria-label={t("field.year")}
              onChange={(e) => onChange({ expYear: e.target.value.replace(/\D/g, "").slice(0, 4) })}
            />
          </div>
        </Field>
      </div>
      <Field label={t("field.securityCode")} htmlFor={codeId}>
        <PasswordInput id={codeId} value={card.code} onChange={(code) => onChange({ code: code.slice(0, 8) })} inputMode="numeric" />
      </Field>
    </EditSection>
  );
}

// ---------------------------------------------------------------------------
// API key
// ---------------------------------------------------------------------------

function ApiKeyFields({ apiKey, onChange }: { apiKey: ApiKeyData; onChange: (patch: Partial<ApiKeyData>) => void }) {
  const { t } = useT();
  const keyId = useId();
  const expiresId = useId();
  return (
    <EditSection title={t("item.apiKeyDetails")}>
      <Field label={t("field.apiKey")} htmlFor={keyId}>
        <PasswordInput id={keyId} value={apiKey.key} onChange={(key) => onChange({ key })} placeholder={t("field.apiKeyPlaceholder")} />
      </Field>
      <TextField label={t("field.keyId")} value={apiKey.keyId} mono onChange={(keyId) => onChange({ keyId })} placeholder={t("field.keyIdPlaceholder")} />
      <TextField
        label={t("field.apiUrl")}
        value={apiKey.url}
        inputMode="url"
        onChange={(url) => onChange({ url })}
        placeholder="https://platform.openai.com/api-keys"
      />
      <Field label={t("field.apiExpires")} htmlFor={expiresId}>
        <DatePicker
          id={expiresId}
          ariaLabel={t("field.apiExpires")}
          value={apiKey.expires}
          onChange={(expires) => onChange({ expires })}
          placeholder={t("field.apiExpiresNone")}
        />
      </Field>
    </EditSection>
  );
}

// ---------------------------------------------------------------------------
// Identity
// ---------------------------------------------------------------------------

function IdentityFields({ identity, onChange }: { identity: IdentityData; onChange: (patch: Partial<IdentityData>) => void }) {
  const { t } = useT();
  const titleId = useId();
  const titles = t("identity.titles").split("|");
  const titleOptions = [
    { value: "", label: "–" },
    ...titles.map((x) => ({ value: x, label: x })),
    ...(identity.title && !titles.includes(identity.title) ? [{ value: identity.title, label: identity.title }] : []),
  ];
  const f = (key: keyof IdentityData, label: string, extra?: { type?: string; inputMode?: "email" | "tel" | "numeric" }) => (
    <TextField label={label} value={identity[key]} onChange={(v) => onChange({ [key]: v })} type={extra?.type} inputMode={extra?.inputMode} />
  );
  return (
    <>
      <EditSection title={t("item.personal")}>
        <div className="form-grid-name">
          <Field label={t("field.title")} htmlFor={titleId}>
            <Select id={titleId} value={identity.title} onChange={(title) => onChange({ title })} options={titleOptions} ariaLabel={t("field.title")} />
          </Field>
          {f("firstName", t("field.firstName"))}
          {f("lastName", t("field.lastName"))}
        </div>
        <div className="form-grid-2">
          {f("company", t("field.company"))}
          {f("username", t("field.username"))}
        </div>
      </EditSection>
      <EditSection title={t("item.contact")}>
        <div className="form-grid-2">
          {f("email", t("field.email"), { inputMode: "email" })}
          {f("phone", t("field.phone"), { type: "tel", inputMode: "tel" })}
        </div>
      </EditSection>
      <EditSection title={t("item.address")}>
        {f("address1", t("field.address1"))}
        {f("address2", t("field.address2"))}
        <div className="form-grid-zip">
          {f("postalCode", t("field.postalCode"))}
          {f("city", t("field.city"))}
        </div>
        <div className="form-grid-2">
          {f("state", t("field.state"))}
          {f("country", t("field.country"))}
        </div>
      </EditSection>
    </>
  );
}

// ---------------------------------------------------------------------------
// Custom fields
// ---------------------------------------------------------------------------

/**
 * The value of a hidden field: masked like a password until the eye toggle,
 * but multi-line, so a list of backup codes keeps its line breaks.
 */
function HiddenValueInput({ value, onChange }: { value: string; onChange: (value: string) => void }) {
  const { t } = useT();
  const [visible, setVisible] = useState(false);
  const rows = Math.min(12, Math.max(1, value.split("\n").length));
  return (
    <div className="input-wrap hidden-value" style={{ ["--actions" as string]: 1 }}>
      <textarea
        className={classNames("input", visible ? "mono" : "masked")}
        value={value}
        data-sensitive=""
        data-masked={visible ? undefined : ""}
        rows={rows}
        onChange={(e) => onChange(e.target.value)}
        aria-label={t("item.value")}
        placeholder={t("item.value")}
        autoComplete="off"
        autoCorrect="off"
        autoCapitalize="off"
        spellCheck={false}
      />
      <div className="input-actions">
        <button
          type="button"
          className="icon-btn"
          onClick={() => setVisible((v) => !v)}
          aria-label={visible ? t("common.hide") : t("common.show")}
          data-tip={visible ? t("common.hide") : t("common.show")}
          aria-pressed={visible}
        >
          {visible ? <EyeOff /> : <Eye />}
        </button>
      </div>
    </div>
  );
}

function CustomFieldsEditor({
  fields,
  onChange,
  backupCodes,
}: {
  fields: CustomField[];
  onChange: (fields: CustomField[]) => void;
  /** Offer "Backup codes" (a hidden multi-line field) – for logins. */
  backupCodes?: boolean;
}) {
  const { t } = useT();
  const confirm = useConfirm();
  const currentFields = useRef(fields);
  currentFields.current = fields;
  // Reveal state belongs to a field. Deleting a row must never reveal its neighbour.
  const [rowIds, setRowIds] = useState(() => fields.map((_, index) => index));
  const nextRowId = useRef(fields.length);
  const appendField = (field: CustomField) => {
    setRowIds([...rowIds, nextRowId.current++]);
    onChange([...fields, field]);
  };
  const removeField = (index: number) => {
    setRowIds(rowIds.filter((_, i) => i !== index));
    onChange(fields.filter((_, i) => i !== index));
  };
  const backupCodesName = t("item.backupCodes");
  const hasBackupCodes = fields.some((f) => f.name.trim().toLowerCase() === backupCodesName.toLowerCase());
  const kinds: { value: FieldKind; label: string }[] = [
    { value: "text", label: t("fieldKind.text") },
    { value: "hidden", label: t("fieldKind.hidden") },
    { value: "boolean", label: t("fieldKind.boolean") },
  ];
  const update = (idx: number, patch: Partial<CustomField>) =>
    onChange(fields.map((f, i) => (i === idx ? { ...f, ...patch } : f)));
  const changeKind = async (field: CustomField, idx: number, kind: FieldKind) => {
    const toBoolean = kind === "boolean" && Boolean(field.value);
    const reveal = kind === "text" && field.kind === "hidden" && Boolean(field.value);
    if (toBoolean || reveal) {
      const accepted = await confirm({
        title: t("item.changeFieldType"),
        message: t(toBoolean ? "item.changeFieldTypeBoolean" : "item.changeFieldTypeText"),
        confirmLabel: t("item.changeFieldTypeAction"),
        tone: "warning",
      });
      if (!accepted || currentFields.current !== fields) return;
    }
    update(idx, {
      kind,
      value: kind === "boolean" ? String(field.value === "true") : field.kind === "boolean" ? "" : field.value,
    });
  };
  return (
    <EditSection title={t("item.customFields")}>
      {fields.length === 0 && <div className="field-hint">{t("item.noCustomFields")}</div>}
      {fields.map((field, idx) => (
        <div key={rowIds[idx]} className="custom-field-row">
          <input
            className="input"
            value={field.name}
            placeholder={t("item.fieldName")}
            aria-label={t("item.fieldName")}
            onChange={(e) => update(idx, { name: e.target.value })}
          />
          {field.kind === "boolean" ? (
            <div className="custom-bool">
              <Switch
                checked={field.value === "true"}
                onChange={(checked) => update(idx, { value: checked ? "true" : "false" })}
                label={field.name || t("item.value")}
              />
              <span className="muted">{field.value === "true" ? t("common.yes") : t("common.no")}</span>
            </div>
          ) : field.kind === "hidden" ? (
            <HiddenValueInput value={field.value} onChange={(value) => update(idx, { value })} />
          ) : (
            <textarea
              className="input custom-field-text"
              rows={1}
              value={field.value}
              placeholder={t("item.value")}
              aria-label={t("item.value")}
              onChange={(e) => update(idx, { value: e.target.value })}
            />
          )}
          <Select
            value={field.kind}
            onChange={(kind) => void changeKind(field, idx, kind)}
            options={kinds}
            ariaLabel={t("item.fieldType")}
          />
          <button
            type="button"
            className="icon-btn danger"
            onClick={() => removeField(idx)}
            aria-label={t("item.removeField")}
            data-tip={t("item.removeField")}
          >
            <X />
          </button>
        </div>
      ))}
      <div>
        <button
          type="button"
          className="btn btn-ghost btn-sm add-btn"
          onClick={() => appendField({ name: "", value: "", kind: "text" })}
        >
          <Plus />
          {t("item.addField")}
        </button>
        {backupCodes && !hasBackupCodes && (
          <button
            type="button"
            className="btn btn-ghost btn-sm add-btn"
            onClick={() => appendField({ name: backupCodesName, value: "", kind: "hidden" })}
          >
            <KeyRound />
            {t("item.addBackupCodes")}
          </button>
        )}
      </div>
    </EditSection>
  );
}

// ---------------------------------------------------------------------------
// Tags
// ---------------------------------------------------------------------------

// The limits of `vault::normalize_tags` in keystead-core, checked here first
// so the backend's `tag_too_long` / `tags_too_many` stay rare.
const TAG_MAX_CHARS = 50;
const TAGS_MAX = 20;

function TagsEditor({
  tags,
  suggestions,
  onChange,
}: {
  tags: string[];
  /** The vault's other tags (suggested while typing). */
  suggestions: string[];
  onChange: (tags: string[]) => void;
}) {
  const { t } = useT();
  const listId = useId();
  const inputRef = useRef<HTMLInputElement>(null);
  const editorRef = useRef<HTMLDivElement>(null);
  const [input, setInput] = useState("");
  const [suggestOpen, setSuggestOpen] = useState(false);
  const [active, setActive] = useState(-1);
  const has = (list: string[], tag: string) => list.some((x) => x.toLowerCase() === tag.toLowerCase());
  const query = input.trim().toLocaleLowerCase();
  const matches = suggestions
    .filter((s) => !has(tags, s) && (!query || s.toLocaleLowerCase().includes(query)) && s.toLocaleLowerCase() !== query)
    .sort((a, b) => Number(!a.toLocaleLowerCase().startsWith(query)) - Number(!b.toLocaleLowerCase().startsWith(query)))
    .slice(0, 8);
  const showSuggestions = suggestOpen && matches.length > 0;
  const tooLong = [...input.trim()].length > TAG_MAX_CHARS;
  const full = tags.length >= TAGS_MAX;
  const error = tooLong ? t("tags.tooLong") : full && input.trim() ? t("tags.tooMany") : null;

  /** Adds `parts` like the core normalises them (trimmed, deduplicated case-insensitively); returns what hit a limit. */
  const addAll = (parts: string[]): string[] => {
    const next = [...tags];
    const rejected: string[] = [];
    for (const part of parts) {
      const tag = part.trim();
      if (!tag || has(next, tag)) continue;
      if ([...tag].length > TAG_MAX_CHARS || next.length >= TAGS_MAX) {
        rejected.push(tag);
        continue;
      }
      next.push(tag);
    }
    if (next.length !== tags.length) onChange(next);
    return rejected;
  };

  const onInput = (value: string) => {
    setSuggestOpen(value.trim() !== "");
    setActive(-1);
    if (!value.includes(",")) {
      setInput(value);
      return;
    }
    // A comma finishes the tag in front of it (a pasted list may hold several); what was refused stays in the input.
    const parts = value.split(",");
    const tail = parts.pop() ?? "";
    const rejected = addAll(parts);
    setInput([...rejected, tail.trimStart()].filter(Boolean).join(", "));
  };

  /** Enter / blur / save shortcut: the typed text becomes a tag unless it is over a limit (the message stays visible then). */
  const commitInput = () => {
    if (error || !input.trim()) return;
    addAll([input]);
    setInput("");
  };

  const pickSuggestion = (tag: string) => {
    addAll([tag]);
    setInput("");
    setSuggestOpen(false);
    setActive(-1);
    inputRef.current?.focus();
  };

  const leaveSuggestions = (next: EventTarget | null) => {
    if (next instanceof Node && (next === inputRef.current || document.getElementById(listId)?.contains(next))) return;
    setSuggestOpen(false);
    commitInput();
  };

  const onKeyDown = (e: ReactKeyboardEvent<HTMLElement>) => {
    if (e.nativeEvent.isComposing) return;
    const mod = e.ctrlKey || e.metaKey;
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      if (!showSuggestions) {
        if (e.key === "ArrowDown" && suggestions.some((s) => !has(tags, s))) {
          e.preventDefault();
          setSuggestOpen(true);
          setActive(0);
        }
        return;
      }
      e.preventDefault();
      setActive((a) => (e.key === "ArrowDown" ? (a + 1) % matches.length : a <= 0 ? matches.length - 1 : a - 1));
      return;
    }
    if (e.key === "Enter" && !mod) {
      // Plain Enter adds the tag (the highlighted suggestion, if any).
      e.preventDefault();
      const chosen = showSuggestions && active >= 0 ? matches[active] : undefined;
      if (chosen) pickSuggestion(chosen);
      else commitInput();
    } else if (mod && (e.key === "Enter" || e.key.toLowerCase() === "s")) {
      // Ctrl+Enter / Ctrl+S save through the window shortcut, which reads
      // the draft: the typed text joins it first – synchronously, before the
      // event bubbles on – as it does via blur when the Save button is clicked.
      flushSync(commitInput);
    } else if (e.key === "Backspace" && input === "" && tags.length > 0) {
      e.preventDefault();
      onChange(tags.slice(0, -1));
    }
  };

  return (
    <EditSection title={t("tags.title")}>
      <div
        ref={editorRef}
        className={`tag-editor ${error ? "invalid" : ""}`}
        onClick={(e) => {
          if (e.target === e.currentTarget) inputRef.current?.focus();
        }}
      >
        {tags.map((tag) => (
          <span key={tag} className="chip tag-chip">
            <Tag aria-hidden />
            <span className="tag-chip-label">{tag}</span>
            <button
              type="button"
              className="tag-chip-remove"
              onClick={() => onChange(tags.filter((x) => x !== tag))}
              data-tip={t("tags.remove", { name: tag })}
              aria-label={t("tags.remove", { name: tag })}
            >
              <X />
            </button>
          </span>
        ))}
        <input
          ref={inputRef}
          className="tag-input"
          value={input}
          role="combobox"
          aria-autocomplete="list"
          aria-expanded={showSuggestions}
          aria-controls={showSuggestions ? listId : undefined}
          aria-activedescendant={showSuggestions && active >= 0 ? `${listId}-${active}` : undefined}
          placeholder={tags.length === 0 ? t("tags.addPlaceholder") : ""}
          aria-label={t("tags.addPlaceholder")}
          aria-invalid={error !== null}
          autoComplete="off"
          spellCheck={false}
          onChange={(e) => onInput(e.target.value)}
          onKeyDown={onKeyDown}
          onBlur={(e) => leaveSuggestions(e.relatedTarget)}
        />
      </div>
      <Suggestions
        id={listId}
        anchorRef={editorRef}
        open={showSuggestions}
        items={matches}
        active={active}
        label={t("tags.suggestions")}
        onHover={setActive}
        onPick={pickSuggestion}
        onClose={() => {
          if (document.activeElement === document.getElementById(listId)) inputRef.current?.focus();
          setSuggestOpen(false);
        }}
        onBlur={(e) => leaveSuggestions(e.relatedTarget)}
        onKeyDown={(e) => {
          if (e.key === "Tab") inputRef.current?.focus();
          else onKeyDown(e);
        }}
        render={(tag) => (
          <>
            <Tag aria-hidden />
            <span>{tag}</span>
          </>
        )}
      />
      {error ? <div className="field-error">{error}</div> : <div className="field-hint">{t("tags.hint")}</div>}
    </EditSection>
  );
}

// ---------------------------------------------------------------------------
// Editor
// ---------------------------------------------------------------------------

export interface ItemEditorProps {
  draft: VaultItem;
  folders: Folder[];
  /** The vault's tags, suggested while typing. */
  knownTags: string[];
  isNew: boolean;
  saving: boolean;
  showErrors: boolean;
  onChange: (draft: VaultItem) => void;
  onSave: () => void;
  onCancel: () => void;
  onDelete: () => void;
}

export function ItemEditor({ draft, folders, knownTags, isNew, saving, showErrors, onChange, onSave, onCancel, onDelete }: ItemEditorProps) {
  const { t } = useT();
  const nameRef = useRef<HTMLInputElement>(null);
  const notesId = useId();
  const folderId = useId();
  const nameMissing = !draft.name.trim();

  useEffect(() => {
    if (isNew) nameRef.current?.focus();
  }, [isNew]);

  useEffect(() => {
    if (showErrors && nameMissing) nameRef.current?.focus();
  }, [showErrors, nameMissing]);

  const set = (patch: Partial<VaultItem>) => onChange({ ...draft, ...patch });
  const folderOptions = [
    { value: "", label: t("folder.none") },
    ...folders.map((f) => ({ value: f.id, label: f.name })),
  ];

  return (
    <form
      className="detail editing"
      onSubmit={(e) => {
        e.preventDefault();
        onSave();
      }}
      noValidate
    >
      <header className="detail-header">
        <Avatar name={draft.name || "?"} type={draft.type} size="lg" site={iconHost(draft)} />
        <div className="detail-title">
          <input
            ref={nameRef}
            className={`input name-input ${showErrors && nameMissing ? "invalid" : ""}`}
            value={draft.name}
            placeholder={t("item.namePlaceholder")}
            aria-label={t("field.name")}
            aria-invalid={showErrors && nameMissing}
            onChange={(e) => set({ name: e.target.value })}
            maxLength={200}
          />
          <div className="detail-chips">
            <span className="chip">
              {TYPE_ICONS[draft.type]}
              {isNew ? t("item.newOfType", { type: t(`type.${draft.type}`) }) : t(`type.${draft.type}`)}
            </span>
            <Select<string>
              id={folderId}
              variant="chip"
              size="sm"
              icon={<FolderIcon aria-hidden />}
              value={draft.folderId ?? ""}
              options={folderOptions}
              onChange={(value) => set({ folderId: value || null })}
              ariaLabel={t("field.folder")}
            />
            {showErrors && nameMissing && <span className="chip danger">{t("item.nameRequired")}</span>}
          </div>
        </div>
        <div className="detail-actions">
          <button
            type="button"
            className={`icon-btn ${draft.favorite ? "on" : ""}`}
            onClick={() => set({ favorite: !draft.favorite })}
            aria-pressed={draft.favorite}
            data-tip={draft.favorite ? t("item.unfavorite") : t("item.makeFavorite")}
            aria-label={draft.favorite ? t("item.unfavorite") : t("item.makeFavorite")}
          >
            <Star fill={draft.favorite ? "currentColor" : "none"} />
          </button>
        </div>
      </header>

      <div className="detail-body">
        {draft.type === "login" && draft.login && (
          <LoginFields
            login={draft.login}
            onChange={(patch) => draft.login && set({ login: { ...draft.login, ...patch } })}
            onUriBlur={(uri) => {
              if (!draft.name.trim()) {
                const suggestion = nameFromUri(uri);
                if (suggestion) set({ name: suggestion });
              }
            }}
          />
        )}
        {draft.type === "card" && draft.card && (
          <CardFields card={draft.card} onChange={(patch) => draft.card && set({ card: { ...draft.card, ...patch } })} />
        )}
        {draft.type === "apiKey" && draft.apiKey && (
          <ApiKeyFields apiKey={draft.apiKey} onChange={(patch) => draft.apiKey && set({ apiKey: { ...draft.apiKey, ...patch } })} />
        )}
        {draft.type === "identity" && draft.identity && (
          <IdentityFields
            identity={draft.identity}
            onChange={(patch) => draft.identity && set({ identity: { ...draft.identity, ...patch } })}
          />
        )}

        {draft.type === "note" && (
          <EditSection title={t("field.notes")}>
            <textarea
              className="input note-textarea"
              value={draft.notes}
              data-sensitive=""
              onChange={(e) => set({ notes: e.target.value })}
              aria-label={t("field.notes")}
              placeholder={t("item.notePlaceholder")}
              rows={10}
            />
          </EditSection>
        )}

        {draft.type !== "note" && (
          <EditSection title={t("field.notes")}>
            <textarea
              id={notesId}
              className="input"
              value={draft.notes}
              data-sensitive=""
              onChange={(e) => set({ notes: e.target.value })}
              aria-label={t("field.notes")}
              placeholder={t("item.notesPlaceholder")}
              rows={4}
            />
          </EditSection>
        )}

        <TagsEditor tags={draft.tags} suggestions={knownTags} onChange={(tags) => set({ tags })} />
        {(draft.type === "login" || draft.type === "note") && (
          <EditSection title={t("discord.section")}>
            <Checkbox checked={!!draft.discord} onChange={(discord) => set({ discord })}>
              {t("discord.share")}
            </Checkbox>
            <div className="field-hint">{t("discord.shareHint")}</div>
          </EditSection>
        )}
        <CustomFieldsEditor fields={draft.fields} onChange={(fields) => set({ fields })} backupCodes={draft.type === "login"} />
      </div>

      <footer className="detail-footer">
        {!isNew && (
          <Button
            variant="danger-ghost"
            icon={<Trash2 />}
            onClick={onDelete}
            disabled={saving}
            data-tip={t("item.moveToTrash")}
            aria-label={t("item.moveToTrash")}
          >
            <span className="hide-narrow">{t("item.moveToTrash")}</span>
          </Button>
        )}
        <span className="spacer" />
        <Button variant="secondary" onClick={onCancel} disabled={saving}>
          {t("common.cancel")}
        </Button>
        <Button type="submit" variant="primary" loading={saving} data-tip={`${t("common.save")} (Ctrl+S)`}>
          {t("common.save")}
        </Button>
      </footer>
    </form>
  );
}
