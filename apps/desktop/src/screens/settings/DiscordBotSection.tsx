import { useCallback, useEffect, useState } from "react";
import { Bot, Copy, FolderOpen, KeyRound, RefreshCw } from "lucide-react";
import { api, pickFolder } from "../../lib/api";
import type { DiscordBotStatus } from "../../lib/types";
import { useT } from "../../i18n";
import { useCopyDiscordBotKey } from "../../state/app";
import { useToast } from "../../components/Toasts";
import { useConfirm } from "../../components/Confirm";
import { Button, Switch } from "../../components/Controls";
import { SettingRow, SettingsSection } from "./SettingsPage";

/**
 * The vault's Discord bot (desktop): on/off, the folder the bot file goes to
 * (a share of the NAS the bot runs on), the bot key (copied in the backend,
 * never shown). See "Discord bot" in docs/ARCHITECTURE.md.
 */
export function DiscordBotSection() {
  const { t, tp, errorText } = useT();
  const toast = useToast();
  const confirm = useConfirm();
  const copyKey = useCopyDiscordBotKey();
  const [status, setStatus] = useState<DiscordBotStatus | null>(null);
  const [busy, setBusy] = useState<string | null>(null);

  const load = useCallback(() => {
    api.discordBotStatus().then(setStatus, () => setStatus(null));
  }, []);
  useEffect(load, [load]);
  // The file is written in the background: show its outcome a moment later.
  useEffect(() => {
    if (!status?.enabled || !status.folder) return;
    const id = window.setInterval(load, 5000);
    return () => window.clearInterval(id);
  }, [load, status?.enabled, status?.folder]);

  const act = async (name: string, f: () => Promise<DiscordBotStatus | null>, success?: string) => {
    setBusy(name);
    try {
      const next = await f();
      if (next) setStatus(next);
      if (success) toast.success(success);
    } catch (err) {
      toast.error(errorText(err));
    } finally {
      setBusy(null);
    }
  };

  const toggle = async (on: boolean) => {
    if (on) {
      await act("toggle", () => api.enableDiscordBot());
      return;
    }
    const ok = await confirm({
      title: t("discord.offTitle"),
      message: t("discord.offText"),
      confirmLabel: t("discord.offConfirm"),
      tone: "danger",
    });
    if (ok) await act("toggle", () => api.disableDiscordBot(true));
  };

  const chooseFolder = async () => {
    const folder = await pickFolder({ title: t("discord.pickTitle"), defaultPath: status?.folder || undefined });
    if (folder) await act("folder", () => api.setDiscordBotFolder(folder));
  };

  const renew = async () => {
    const ok = await confirm({
      title: t("discord.renewTitle"),
      message: t("discord.renewText"),
      confirmLabel: t("discord.renew"),
      tone: "warning",
    });
    if (ok) await act("renew", () => api.renewDiscordBotKey(), t("discord.renewed"));
  };

  if (!status) return null;
  return (
    <SettingsSection id="discord" title={t("discord.title")} description={t("discord.desc")}>
      <SettingRow
        title={
          <>
            <Bot size={15} className="inline-icon" />
            {t("discord.enable")}
          </>
        }
        description={t("discord.enableDesc")}
      >
        <Switch checked={status.enabled} onChange={(v) => void toggle(v)} label={t("discord.enable")} disabled={busy !== null} />
      </SettingRow>
      {status.enabled && (
        <>
          <SettingRow
            title={t("discord.folder")}
            description={
              status.folder ? <code className="path selectable">{status.folder}</code> : t("discord.folderNone")
            }
          >
            <Button variant="secondary" icon={<FolderOpen />} loading={busy === "folder"} disabled={busy !== null} onClick={() => void chooseFolder()}>
              {t("discord.pickFolder")}
            </Button>
          </SettingRow>
          <SettingRow title={t("discord.shareAll")} description={t("discord.shareAllDesc")}>
            <Switch
              checked={status.shareAll}
              onChange={(v) => void act("shareAll", () => api.setDiscordBotShareAll(v))}
              label={t("discord.shareAll")}
              disabled={busy !== null}
            />
          </SettingRow>
          <SettingRow title={t("discord.key")} description={t("discord.keyDesc")}>
            <div className="setting-actions">
              <Button variant="secondary" icon={<Copy />} disabled={busy !== null} onClick={() => void copyKey(t("discord.key"))}>
                {t("discord.copyKey")}
              </Button>
              <Button variant="secondary" icon={<KeyRound />} loading={busy === "renew"} disabled={busy !== null} onClick={() => void renew()}>
                {t("discord.renew")}
              </Button>
            </div>
          </SettingRow>
          <SettingRow
            title={tp("discord.items", status.itemCount)}
            description={
              status.lastError
                ? t("discord.writeFailed", { error: status.lastError.replace(/^io:/, "") })
                : status.lastWrittenAt
                  ? t("discord.writtenAt", { time: new Date(status.lastWrittenAt).toLocaleString() })
                  : t("discord.itemsDesc")
            }
          >
            <Button
              variant="secondary"
              icon={<RefreshCw />}
              loading={busy === "write"}
              disabled={busy !== null || !status.folder}
              onClick={() => void act("write", () => api.writeDiscordBotFile(), t("discord.written"))}
            >
              {t("discord.writeNow")}
            </Button>
          </SettingRow>
        </>
      )}
    </SettingsSection>
  );
}
