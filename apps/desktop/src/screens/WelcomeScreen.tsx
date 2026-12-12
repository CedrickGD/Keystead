import { useEffect, useId, useState, type FormEvent, type ReactNode } from "react";
import {
  ArrowLeft,
  BookOpen,
  Check,
  ChevronRight,
  ClipboardCopy,
  Cloud,
  FolderInput,
  FolderOpen,
  HardDrive,
  KeyRound,
  LifeBuoy,
  MonitorSmartphone,
  Plug,
  Plus,
  Puzzle,
  RefreshCw,
  Server,
  TriangleAlert,
} from "lucide-react";
import { api } from "../lib/api";
import type { VaultInfo } from "../lib/types";
import { useT } from "../i18n";
import { useApp } from "../state/app";
import { Logo } from "../components/Logo";
import { Button, Field, Switch } from "../components/Controls";
import { DesktopSyncSection, SettingRow } from "./settings/SettingsPage";
import { useMirror } from "../state/mirror";
import { FolderOfferList } from "../components/FolderOfferDialog";
import { RecoveryKeyReveal } from "../components/RecoveryKey";
import { ImportFlow } from "../components/import/ImportFlow";
import { useNoDropTargetMode } from "../components/import/FileDrop";
import { startOnSettings } from "../lib/startView";
import { isPhonePlatform } from "../lib/phone";
import { useFolderSync } from "../state/sync";
import {
  PhoneServerDialog,
  SyncFileList,
  SyncSteps,
  errorSourceOf,
  failedFile,
  folderLost,
  providerName,
  providerOf,
  useSyncErrorText,
} from "../components/FolderSync";
import { DropboxDialog } from "../components/DropboxDialog";
import { GdriveDialog } from "../components/GdriveDialog";
import { SmbDialog } from "../components/SmbDialog";
import { clearRecoveryUnconfirmed, markRecoveryUnconfirmed } from "../lib/recoveryMarker";
import {
  MasterPasswordFields,
  masterPasswordProblem,
  useStrength,
  type MasterPasswordState,
} from "../components/MasterPasswordFields";

type Mode = "choose" | "create" | "import" | "join";

export function WelcomeScreen() {
  const { t } = useT();
  const { vaults, showUnlock, info } = useApp();
  const [mode, setMode] = useState<Mode>("choose");
  const firstRun = vaults.length === 0;

  // The phone: get the vault from the cloud folder, or create one there
  // (no import and no recovery key on the phone – both PC-only).
  if (isPhonePlatform(info.platform)) {
    if (mode !== "choose") return <CreateVaultWizard withImport={false} phone onBack={() => setMode("choose")} />;
    return <PhoneWelcome onCreate={() => setMode("create")} />;
  }

  if (mode === "join") return <JoinFromSync onBack={() => setMode("choose")} />;
  if (mode !== "choose") {
    return <CreateVaultWizard withImport={mode === "import"} onBack={() => setMode("choose")} />;
  }

  return (
    <div className="auth-screen">
      <div className="welcome">
        {!firstRun && (
          <button type="button" className="btn btn-ghost btn-sm welcome-back" onClick={showUnlock}>
            <ArrowLeft />
            {t("welcome.backToUnlock")}
          </button>
        )}
        <div className="welcome-hero">
          <Logo size={64} title="Keystead" />
          <h1>{firstRun ? t("welcome.title") : t("welcome.titleAnother")}</h1>
          <p>{t("welcome.subtitle")}</p>
        </div>

        <div className="welcome-choices">
          <button type="button" className="choice-card" onClick={() => setMode("create")}>
            <span className="choice-icon">
              <Logo variant="glyph" />
            </span>
            <span className="choice-text">
              <span className="choice-title">{t("welcome.createTitle")}</span>
              <span className="choice-desc">{t("welcome.createDesc")}</span>
            </span>
            <ChevronRight className="choice-chevron" />
          </button>
          <button type="button" className="choice-card" onClick={() => setMode("import")}>
            <span className="choice-icon muted-icon">
              <FolderInput />
            </span>
            <span className="choice-text">
              <span className="choice-title">{t("welcome.importTitle")}</span>
              <span className="choice-desc">{t("welcome.importDesc")}</span>
            </span>
            <ChevronRight className="choice-chevron" />
          </button>
          <button type="button" className="choice-card choice-card-wide" onClick={() => setMode("join")}>
            <span className="choice-icon">
              <MonitorSmartphone />
            </span>
            <span className="choice-text">
              <span className="choice-title">{t("welcome.joinTitle")}</span>
              <span className="choice-desc">{t("welcome.joinDesc")}</span>
            </span>
            <ChevronRight className="choice-chevron" />
          </button>
        </div>

        <ul className="welcome-features">
          <li>
            <HardDrive />
            <span>
              <strong>{t("welcome.featLocal")}</strong>
              {t("welcome.featLocalDesc")}
            </span>
          </li>
          <li>
            <KeyRound />
            <span>
              <strong>{t("welcome.featCrypto")}</strong>
              {t("welcome.featCryptoDesc")}
            </span>
          </li>
          <li>
            <Plug />
            <span>
              <strong>{t("welcome.featBrowser")}</strong>
              {t("welcome.featBrowserDesc")}
            </span>
          </li>
        </ul>
      </div>
    </div>
  );
}

/**
 * Desktop: "Von einem anderen Gerät holen" – a PC without a vault (or with
 * others) joins the sync another device already uses (phone or PC): the
 * same method picker as Settings → Synchronisierung (`DesktopSyncSection`),
 * then the vaults found there that this PC does not have (`folder_offers`);
 * "Übernehmen" (`adopt_folder_vault`) puts one into the vault list and the
 * unlock screen opens – it unlocks with its own master password. Any number
 * of devices can share one folder, server or account ("Cloud-folder mirror
 * (desktop) and phone link" in docs/ARCHITECTURE.md).
 */
function JoinFromSync({ onBack }: { onBack: () => void }) {
  const { t } = useT();
  const { settings, showUnlock } = useApp();
  const mirror = useMirror();
  const linked = settings.mirrorFolder !== null || settings.syncServer !== null || settings.syncCloud !== null;
  const offers = mirror?.offers ?? [];
  const remote = settings.mirrorFolder === null && linked;
  return (
    <div className="auth-screen">
      <div className="welcome join-sync">
        <button type="button" className="btn btn-ghost btn-sm welcome-back" onClick={onBack}>
          <ArrowLeft />
          {t("common.back")}
        </button>
        <div className="welcome-hero">
          <span className="choice-icon join-hero-icon">
            <MonitorSmartphone />
          </span>
          <h1>{t("join.title")}</h1>
          <p>{t("join.subtitle")}</p>
        </div>
        <ol className="guide-steps join-steps">
          {(
            [
              ["join.step1Title", "join.step1Text", false],
              ["join.step2Title", "join.step2Text", linked],
              ["join.step3Title", "join.step3Text", false],
            ] as const
          ).map(([title, text, done], i) => (
            <li key={title} className={`guide-step ${done ? "done" : ""}`}>
              <span className="guide-num">{done ? <Check /> : i + 1}</span>
              <div className="guide-body">
                <strong>{t(title)}</strong>
                <p>{t(text)}</p>
              </div>
            </li>
          ))}
        </ol>
        <DesktopSyncSection id="join-sync" title={t("join.methodTitle")} description={t("join.methodDesc")} />
        <section className="settings-section" aria-labelledby="join-vaults-title">
          <div className="settings-section-head">
            <h2 id="join-vaults-title">{t("join.vaultsTitle")}</h2>
          </div>
          <div className="card settings-card join-vaults">
            {!linked ? (
              <p className="subtle">{t("join.pickFirst")}</p>
            ) : offers.length > 0 ? (
              <FolderOfferList onAdopted={showUnlock} />
            ) : (
              <p className="join-waiting" role="status">
                <span className="spinner" aria-hidden />
                <span>{remote ? t("join.waitingRemote") : t("join.waiting")}</span>
              </p>
            )}
          </div>
        </section>
      </div>
    </div>
  );
}

/**
 * The phone's welcome (no vault yet, or "Neuen Tresor erstellen" on the
 * unlock screen): what the app is, and the two ways to a vault – the
 * cloud-folder sync (docs/ARCHITECTURE.md, "Cloud-folder sync (phone)": the
 * PC keeps a copy in a folder of the user's own cloud, the phone links that
 * folder in the system picker) or a new vault made here (local only until
 * a folder is linked; the PC asks before it takes it). Once a vault has
 * arrived the app moves on to the unlock screen (App.tsx).
 */
function PhoneWelcome({ onCreate }: { onCreate: () => void }) {
  const { t } = useT();
  const { vaults, showUnlock } = useApp();
  const firstRun = vaults.length === 0;
  return (
    <div className="auth-screen">
      <div className="welcome phone-welcome">
        {!firstRun && (
          <button type="button" className="btn btn-ghost btn-sm welcome-back" onClick={showUnlock}>
            <ArrowLeft />
            {t("welcome.backToUnlock")}
          </button>
        )}
        <div className="welcome-hero">
          <Logo size={64} title="Keystead" />
          <h1>{firstRun ? t("welcome.title") : t("welcome.titleAnother")}</h1>
          <p>{t("welcome.phoneSubtitle")}</p>
        </div>

        <section className="welcome-slot sync-slot" data-slot="vault-source" aria-labelledby="welcome-slot-title">
          <PhoneVaultSource />
        </section>

        <div className="welcome-or" aria-hidden>
          <span>{t("welcome.or")}</span>
        </div>
        <button type="button" className="choice-card" onClick={onCreate}>
          <span className="choice-icon">
            <Plus />
          </span>
          <span className="choice-text">
            <span className="choice-title">{t("welcome.phoneCreateTitle")}</span>
            <span className="choice-desc">{t("welcome.phoneCreateDesc")}</span>
          </span>
          <ChevronRight className="choice-chevron" />
        </button>

        <ul className="welcome-features">
          <li>
            <HardDrive />
            <span>
              <strong>{t("welcome.featLocal")}</strong>
              {t("welcome.phoneFeatLocalDesc")}
            </span>
          </li>
          <li>
            <KeyRound />
            <span>
              <strong>{t("welcome.featCrypto")}</strong>
              {t("welcome.featCryptoDesc")}
            </span>
          </li>
          <li>
            <ClipboardCopy />
            <span>
              <strong>{t("welcome.phoneFeatLookup")}</strong>
              {t("welcome.phoneFeatLookupDesc")}
            </span>
          </li>
        </ul>
      </div>
    </div>
  );
}

/**
 * The welcome slot: the way to the first vault – a cloud folder, a WebDAV
 * server (stage 2c) or a cloud account (stage 2d) – or the linked folder's,
 * server's or account's state (an account: sign in again, or choose another
 * connection).
 */
function PhoneVaultSource() {
  const { t } = useT();
  const { info } = useApp();
  const folderSync = useFolderSync();
  const [cloudForm, setCloudForm] = useState<"dropbox" | "gdrive" | null>(null);
  const errorFor = useSyncErrorText();
  const [serverForm, setServerForm] = useState<"new" | "edit" | null>(null);
  const [smbForm, setSmbForm] = useState<"new" | "edit" | null>(null);
  const status = folderSync?.status ?? null;
  const busy = folderSync?.busy ?? null;
  const linked = status?.linked === true;
  const server = status?.kind === "webdav" ? status.server : null;
  const smb = status?.kind === "smb" ? status.smb : null;
  const provider = providerOf(status);
  const lost = folderLost(status);
  const syncing = Boolean(status?.syncing) || busy === "sync";
  // A vault file could not be synced (read from the folder or written to
  // it): not "no vault yet".
  const failed = failedFile(status) !== null;
  const linkedTitle = failed
    ? t("sync.linkedFailedTitle")
    : provider === "gdrive"
      ? t("sync.gdriveEmptyTitle")
      : provider === "dropbox"
        ? t("sync.dropboxEmptyTitle")
        : t("sync.linkedEmptyTitle", { folder: status?.folderName ?? "" });
  const account = status?.cloud ? status.cloud.email || status.cloud.name : "";

  return (
    <>
      <div className="sync-slot-head">
        <span className="choice-icon muted-icon" aria-hidden>
          <MonitorSmartphone />
        </span>
        <h2 className="choice-title" id="welcome-slot-title">
          {linked && !lost ? linkedTitle : t("sync.welcomeTitle")}
        </h2>
      </div>

      {linked && !lost ? (
        <>
          <p className="choice-desc">
            {failed
              ? t("sync.linkedFailedText")
              : provider
                ? t("sync.cloudLinkedEmptyText", { account })
                : t("sync.linkedEmptyText")}
          </p>
          {status?.lastError && (
            <div className="callout callout-warning" role="status">
              <TriangleAlert />
              <span>{errorFor(status.lastError, errorSourceOf(status))}</span>
            </div>
          )}
          {status && <SyncFileList files={status.files} />}
          <div className="sync-actions">
            <Button
              variant="primary"
              block
              icon={<RefreshCw />}
              loading={syncing}
              disabled={busy !== null && busy !== "sync"}
              onClick={() => void folderSync?.sync()}
            >
              {t("sync.syncNow")}
            </Button>
            {provider ? (
              <>
                <Button
                  variant="secondary"
                  block
                  icon={<KeyRound />}
                  loading={busy === provider}
                  disabled={busy !== null && busy !== provider}
                  onClick={() => setCloudForm(provider)}
                >
                  {t("sync.signInAgain")}
                </Button>
                <Button
                  variant="ghost"
                  block
                  loading={busy === "unlink"}
                  disabled={busy !== null && busy !== "unlink"}
                  onClick={() => void folderSync?.unlink()}
                >
                  {t("sync.otherMethod")}
                </Button>
              </>
            ) : smb ? (
              <Button
                variant="secondary"
                block
                icon={<HardDrive />}
                loading={busy === "smb"}
                disabled={busy !== null && busy !== "smb"}
                onClick={() => setSmbForm("edit")}
              >
                {t("sync.changeSmb")}
              </Button>
            ) : server ? (
              <Button
                variant="secondary"
                block
                icon={<Server />}
                loading={busy === "server"}
                disabled={busy !== null && busy !== "server"}
                onClick={() => setServerForm("edit")}
              >
                {t("sync.changeServer")}
              </Button>
            ) : (
              <Button
                variant="secondary"
                block
                icon={<FolderOpen />}
                loading={busy === "link"}
                disabled={busy !== null && busy !== "link"}
                onClick={() => void folderSync?.link()}
              >
                {t("sync.otherFolder")}
              </Button>
            )}
          </div>
        </>
      ) : (
        <>
          {lost && (
            <div className="callout callout-warning" role="status">
              <TriangleAlert />
              <span>{errorFor("unsupported:folder_access_lost")}</span>
            </div>
          )}
          <SyncSteps />
          <Button
            variant="primary"
            block
            icon={<FolderOpen />}
            loading={busy === "link"}
            disabled={!folderSync || busy !== null}
            onClick={() => void folderSync?.link()}
          >
            {lost ? t("sync.repick") : t("sync.pickFolder")}
          </Button>
          <Button
            variant="secondary"
            block
            icon={<Server />}
            loading={busy === "server"}
            disabled={!folderSync || busy !== null}
            onClick={() => setServerForm("new")}
          >
            {t("sync.connectServer")}
          </Button>
          <Button
            variant="secondary"
            block
            icon={<HardDrive />}
            loading={busy === "smb"}
            disabled={!folderSync || busy !== null}
            onClick={() => setSmbForm("new")}
          >
            {t("sync.connectSmb")}
          </Button>
          {info.syncProviders.includes("dropbox") && (
            <Button
              variant="secondary"
              block
              icon={<Cloud />}
              loading={busy === "dropbox"}
              disabled={!folderSync || busy !== null}
              onClick={() => setCloudForm("dropbox")}
            >
              {t("sync.connectDropbox")}
            </Button>
          )}
          {info.syncProviders.includes("gdrive") && (
            <Button
              variant="secondary"
              block
              icon={<HardDrive />}
              loading={busy === "gdrive"}
              disabled={!folderSync || busy !== null}
              onClick={() => setCloudForm("gdrive")}
            >
              {t("sync.connectGdrive")}
            </Button>
          )}
        </>
      )}
      {cloudForm === "dropbox" && folderSync && (
        <DropboxDialog onConnect={folderSync.linkDropbox} onClose={() => setCloudForm(null)} />
      )}
      {smbForm && folderSync && (
        <SmbDialog initial={smbForm === "edit" ? smb : null} onConnect={folderSync.linkSmb} onClose={() => setSmbForm(null)} />
      )}
      {cloudForm === "gdrive" && folderSync && (
        <GdriveDialog onConnect={folderSync.linkGdrive} onClose={() => setCloudForm(null)} />
      )}
      <p className="subtle sync-note">
        {provider
          ? t("sync.cloudNote", { provider: providerName(provider) })
          : server || smb
            ? t("sync.serverNote")
            : t("sync.folderNote")}
      </p>
      {serverForm && (
        <PhoneServerDialog initial={serverForm === "edit" ? server : null} onClose={() => setServerForm(null)} />
      )}
    </>
  );
}

type Step = "vault" | "import" | "recovery";

function Stepper({ steps, current }: { steps: { id: Step; label: string }[]; current: Step }) {
  const currentIdx = steps.findIndex((s) => s.id === current);
  return (
    <ol className="stepper">
      {steps.map((step, idx) => (
        <li key={step.id} className={idx < currentIdx ? "done" : idx === currentIdx ? "current" : ""}>
          <span className="stepper-dot">{idx < currentIdx ? <Check /> : idx + 1}</span>
          <span className="stepper-label">{step.label}</span>
        </li>
      ))}
    </ol>
  );
}

/**
 * `phone`: only the vault step – no recovery key (PC-only) and no browser
 * extension; the new vault opens right away.
 */
function CreateVaultWizard({ withImport, phone = false, onBack }: { withImport: boolean; phone?: boolean; onBack: () => void }) {
  const { t } = useT();
  const { vaults, enterVault } = useApp();
  const [step, setStep] = useState<Step>("vault");
  const [created, setCreated] = useState<VaultInfo | null>(null);
  // The vault exists from here on: a dropped file without a target is about
  // finishing the setup, not about creating or unlocking a vault.
  useNoDropTargetMode(created ? "finishSetup" : null);

  const steps: { id: Step; label: string }[] = [
    { id: "vault", label: t("wizard.stepVault") },
    ...(withImport ? [{ id: "import" as Step, label: t("wizard.stepImport") }] : []),
    ...(phone ? [] : [{ id: "recovery" as Step, label: t("wizard.stepRecovery") }]),
  ];

  // "Anleitung" on the last step: Settings → Browser-Integration once the vault opens.
  const [extensionGuide, setExtensionGuide] = useState(false);

  const finish = () => {
    if (!created) return;
    if (extensionGuide) startOnSettings("browser");
    enterVault(created);
  };

  return (
    <div className="auth-screen">
      <div className="auth-card wizard">
        <div className="wizard-top">
          {step === "vault" ? (
            <button type="button" className="icon-btn" onClick={onBack} aria-label={t("common.back")} title={t("common.back")}>
              <ArrowLeft />
            </button>
          ) : (
            <span style={{ width: 32 }} />
          )}
          {steps.length > 1 ? <Stepper steps={steps} current={step} /> : <span />}
          <span style={{ width: 32 }} />
        </div>

        {step === "vault" && (
          <CreateVaultStep
            withImport={withImport}
            firstRun={vaults.length === 0}
            phone={phone}
            onCreated={(info) => {
              if (phone) {
                enterVault(info);
                return;
              }
              setCreated(info);
              setStep(withImport ? "import" : "recovery");
            }}
          />
        )}
        {step === "import" && <ImportStep onDone={() => setStep("recovery")} />}
        {step === "recovery" && (
          <RecoveryStep
            onDone={finish}
            extension={
              <ExtensionCard guideQueued={extensionGuide} onToggleGuide={() => setExtensionGuide((queued) => !queued)} />
            }
          />
        )}
      </div>
    </div>
  );
}

/**
 * Step "Tresor": name and master password. On the very first start (no vault
 * yet) it also offers the global setting "Website-Icons automatisch laden",
 * so the user decides before anything could be fetched.
 */
function CreateVaultStep({
  withImport,
  firstRun,
  phone,
  onCreated,
}: {
  withImport: boolean;
  firstRun: boolean;
  /** The phone: no website icons (no network), the recovery key comes later on the PC. */
  phone: boolean;
  onCreated: (info: VaultInfo) => void;
}) {
  const { t, errorText } = useT();
  const { settings, updateSettings, phoneLayout } = useApp();
  const nameId = useId();
  const iconsId = useId();
  const [name, setName] = useState(firstRun ? t("welcome.defaultVaultName") : "");
  const [master, setMaster] = useState<MasterPasswordState>({ password: "", confirm: "" });
  const [websiteIcons, setWebsiteIcons] = useState(settings.websiteIcons);
  const [showErrors, setShowErrors] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const strength = useStrength(master.password);

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    setShowErrors(true);
    setError(null);
    if (!name.trim()) return;
    setBusy(true);
    try {
      // Evaluate the final value (the live meter is debounced).
      const finalStrength = master.password ? await api.passwordStrength(master.password) : null;
      if (masterPasswordProblem(master, finalStrength)) return;
      // Saved before the vault exists: an import in the next step starts the
      // icon fetcher ~2 s after it finishes. A failed save toasts; stay here.
      if (firstRun && !phone && websiteIcons !== settings.websiteIcons && !(await updateSettings({ websiteIcons }))) return;
      const info = await api.createVault(name.trim(), master.password);
      onCreated(info);
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <form className="wizard-body" onSubmit={submit} noValidate>
      <div className="wizard-heading">
        <h1 className="auth-title">{withImport ? t("wizard.createForImportTitle") : t("wizard.createTitle")}</h1>
        <p className="muted">{withImport ? t("wizard.createForImportDesc") : t("wizard.createDesc")}</p>
      </div>

      <Field label={t("wizard.vaultName")} htmlFor={nameId} error={showErrors && !name.trim() ? t("wizard.nameRequired") : null}>
        <input
          id={nameId}
          className="input lg"
          value={name}
          placeholder={t("wizard.vaultNamePlaceholder")}
          onChange={(e) => setName(e.target.value)}
          maxLength={80}
          autoFocus={!phoneLayout}
        />
      </Field>

      <MasterPasswordFields
        value={master}
        onChange={setMaster}
        showErrors={showErrors}
        strength={strength}
        labels={{ password: t("master.label") }}
      />

      <div className="callout callout-warning">
        <TriangleAlert />
        <span>
          <strong>{t("wizard.noRecoveryTitle")}</strong> {phone ? t("wizard.noRecoveryTextPhone") : t("wizard.noRecoveryText")}
        </span>
      </div>

      {phone && (
        <div className="callout callout-info">
          <MonitorSmartphone />
          <span>{t("wizard.phoneLocalNote")}</span>
        </div>
      )}

      {firstRun && !phone && (
        <div className="wizard-setting">
          <SettingRow title={t("settings.websiteIcons")} description={t("wizard.websiteIconsHint")} htmlFor={iconsId}>
            <Switch id={iconsId} checked={websiteIcons} onChange={setWebsiteIcons} label={t("settings.websiteIcons")} />
          </SettingRow>
        </div>
      )}

      {error && <div className="field-error">{error}</div>}

      <Button type="submit" variant="primary" size="lg" block loading={busy}>
        {t("wizard.createButton")}
      </Button>
    </form>
  );
}

/** The setup wizard's import step: the import dialog's flow inline (skippable). */
function ImportStep({ onDone }: { onDone: () => void }) {
  return (
    <ImportFlow variant="wizard" onFinish={onDone}>
      {(layout) => (
        <form
          className="wizard-body"
          noValidate
          onSubmit={(e) => {
            e.preventDefault();
            layout.onSubmit();
          }}
        >
          <div className="wizard-heading">
            <h1 className="auth-title">{layout.title}</h1>
            {layout.subtitle && <p className="muted">{layout.subtitle}</p>}
          </div>
          {layout.body}
          <div className="wizard-actions">{layout.footer}</div>
        </form>
      )}
    </ImportFlow>
  );
}

/**
 * Optional pointer to the browser extension on the wizard's last step: the
 * folder the app keeps it in and the full guide (Settings →
 * Browser-Integration), which opens once the wizard is finished.
 */
function ExtensionCard({ guideQueued, onToggleGuide }: { guideQueued: boolean; onToggleGuide: () => void }) {
  const { t, errorText } = useT();
  const [dir, setDir] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    api
      .browserStatus()
      .then((status) => {
        if (!cancelled) setDir(status.extensionDir);
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, []);

  const openFolder = async () => {
    setError(null);
    try {
      await api.openExtensionDir();
    } catch (err) {
      setError(errorText(err));
    }
  };

  return (
    <section className="wizard-ext" aria-labelledby="wizard-ext-title">
      <span className="wizard-ext-icon" aria-hidden>
        <Puzzle />
      </span>
      <div className="wizard-ext-body">
        <div className="wizard-ext-title" id="wizard-ext-title">
          {t("wizard.extTitle")}
          <span className="chip">{t("wizard.extOptional")}</span>
        </div>
        <div className="wizard-ext-text">{t("wizard.extText")}</div>
        {dir && (
          <code className="wizard-ext-path selectable" title={dir}>
            {dir}
          </code>
        )}
        <div className="wizard-ext-actions">
          <Button size="sm" variant="secondary" icon={<FolderOpen />} onClick={() => void openFolder()}>
            {t("browser.openFolder")}
          </Button>
          <Button
            size="sm"
            variant="ghost"
            icon={guideQueued ? <Check /> : <BookOpen />}
            aria-pressed={guideQueued}
            onClick={onToggleGuide}
          >
            {guideQueued ? t("wizard.extGuideQueued") : t("wizard.extGuide")}
          </Button>
        </div>
        {guideQueued && <div className="wizard-ext-hint">{t("wizard.extGuideHint")}</div>}
        {error && <div className="field-error">{error}</div>}
      </div>
    </section>
  );
}

function RecoveryStep({ onDone, extension }: { onDone: () => void; extension: ReactNode }) {
  const { t, errorText } = useT();
  const [key, setKey] = useState<string | null>(null);
  const [confirmed, setConfirmed] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const create = async () => {
    setBusy(true);
    setError(null);
    try {
      const created = await api.createRecoveryKey();
      markRecoveryUnconfirmed();
      setKey(created);
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(false);
    }
  };

  if (key) {
    return (
      <div className="wizard-body">
        <div className="wizard-heading">
          <h1 className="auth-title">{t("recovery.yourKey")}</h1>
          <p className="muted">{t("recovery.yourKeyDesc")}</p>
        </div>
        <RecoveryKeyReveal value={key} confirmed={confirmed} onConfirmedChange={setConfirmed} />
        <Button
          variant="primary"
          size="lg"
          block
          disabled={!confirmed}
          onClick={() => {
            clearRecoveryUnconfirmed();
            onDone();
          }}
        >
          {t("wizard.finish")}
        </Button>
      </div>
    );
  }

  return (
    <div className="wizard-body">
      <div className="wizard-heading">
        <div className="success-badge">
          <Check />
        </div>
        <h1 className="auth-title">{t("wizard.createdTitle")}</h1>
        <p className="muted">{t("wizard.createdDesc")}</p>
      </div>
      <div className="recovery-offer">
        <span className="choice-icon">
          <LifeBuoy />
        </span>
        <div>
          <div className="recovery-offer-title">{t("recovery.offerTitle")}</div>
          <p className="muted">{t("recovery.offerText")}</p>
        </div>
      </div>
      {error && <div className="field-error">{error}</div>}
      <div className="wizard-actions">
        <Button variant="ghost" onClick={onDone}>
          {t("recovery.later")}
        </Button>
        <Button variant="primary" size="lg" loading={busy} onClick={() => void create()} autoFocus>
          {t("recovery.create")}
        </Button>
      </div>
      {extension}
    </div>
  );
}
