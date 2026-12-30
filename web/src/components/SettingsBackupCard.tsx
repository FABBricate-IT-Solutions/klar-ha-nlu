import { DownloadIcon, FileArchiveIcon, ShieldAlertIcon, UploadIcon } from "lucide-react";
import { useRef, useState } from "react";
import { toast } from "sonner";
import { api, download, uploadSettingsBackup } from "../api";
import type { Messages } from "../i18n";
import type { Settings } from "../types";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { SettingsToggle } from "./SettingsToggle";

export function SettingsBackupCard({
  t,
  onSettings,
  onRestored,
}: {
  t: Messages;
  onSettings: (settings: Settings) => void;
  onRestored?: () => void;
}) {
  const fileRef = useRef<HTMLInputElement>(null);
  const [includeKey, setIncludeKey] = useState(false);
  const [picked, setPicked] = useState<File | null>(null);
  const [confirmSecrets, setConfirmSecrets] = useState(false);
  const [confirmRestore, setConfirmRestore] = useState(false);
  const [status, setStatus] = useState("");

  const pull = async (secrets: boolean) => {
    const path = secrets ? "/api/v2/settings/backup?secrets=1" : "/api/v2/settings/backup";
    await download(path, "klar-settings.tar.gz");
    toast.success(t.settingsBackupDownload);
    setStatus(t.settingsBackupDownload);
  };

  const startDownload = () => {
    if (includeKey) {
      setConfirmSecrets(true);
      return;
    }
    void pull(false).catch(() => {
      toast.error(t.settingsBackupRestoreFail);
      setStatus(t.settingsBackupRestoreFail);
    });
  };

  const restore = async () => {
    if (!picked) {
      return;
    }
    await uploadSettingsBackup(picked);
    const next = await api.settings();
    onSettings(next);
    onRestored?.();
    setPicked(null);
    if (fileRef.current) {
      fileRef.current.value = "";
    }
    toast.success(t.settingsBackupRestoreOk);
    setStatus(t.settingsBackupRestoreOk);
  };

  return (
    <>
      <Card className="w-full klar-surface-card">
        <CardHeader className="pb-3">
          <CardTitle className="flex items-center gap-2">
            <FileArchiveIcon className="size-4 text-primary" aria-hidden="true" />
            {t.settingsBackup}
          </CardTitle>
          <CardDescription>{t.settingsBackupHint}</CardDescription>
        </CardHeader>
        <CardContent className="grid grid-cols-1 gap-4 md:grid-cols-2">
          <div className="klar-backup-pane">
            <div className="flex items-center gap-2 text-sm font-medium text-foreground">
              <DownloadIcon className="size-4 text-primary" aria-hidden="true" />
              <span>{t.settingsBackupDownload}</span>
            </div>
            <SettingsToggle
              id="klar-backup-secrets"
              label={t.settingsBackupIncludeKey}
              description={t.settingsBackupIncludeKeyHint}
              checked={includeKey}
              onCheckedChange={setIncludeKey}
            />
            <div className="pt-1">
              <Button variant="default" type="button" onClick={startDownload}>
                <DownloadIcon className="size-4" />
                {t.settingsBackupDownload}
              </Button>
            </div>
          </div>

          <div className="klar-backup-pane">
            <div className="flex items-center gap-2 text-sm font-medium text-foreground">
              <UploadIcon className="size-4 text-primary" aria-hidden="true" />
              <span>{t.settingsBackupRestore}</span>
            </div>
            <input
              ref={fileRef}
              className="sr-only w-px max-w-px"
              type="file"
              accept=".tar.gz,.tgz,.tar,.gz,application/gzip,application/x-tar"
              onChange={(ev) => setPicked(ev.target.files?.[0] || null)}
            />
            <button
              type="button"
              className="klar-dropzone-btn"
              onClick={() => fileRef.current?.click()}
            >
              <UploadIcon className="size-5 text-primary" aria-hidden="true" />
              <span className="text-sm font-medium text-foreground">
                {picked ? picked.name : t.settingsBackupPickFile}
              </span>
              <span className="mono text-[11px] text-muted-foreground">
                {picked ? `${(picked.size / 1024).toFixed(1)} KB` : ".tar.gz / .tgz"}
              </span>
            </button>
            <div className="flex flex-wrap items-center justify-between gap-2 pt-1">
              <Button variant="outline" type="button" disabled={!picked} onClick={() => setConfirmRestore(true)}>
                <ShieldAlertIcon className="size-4" />
                {t.settingsBackupRestore}
              </Button>
              {status ? <span className="caption m-0">{status}</span> : null}
            </div>
          </div>
        </CardContent>
      </Card>
      <AlertDialog open={confirmSecrets} onOpenChange={setConfirmSecrets}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{t.settingsBackupIncludeKey}</AlertDialogTitle>
            <AlertDialogDescription>{t.settingsBackupIncludeKeyConfirm}</AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t.cancel}</AlertDialogCancel>
            <AlertDialogAction
              onClick={() => {
                // Close before the download so a second click cannot re-fire (U-21).
                setConfirmSecrets(false);
                void pull(true).catch(() => {
                  toast.error(t.settingsBackupRestoreFail);
                  setStatus(t.settingsBackupRestoreFail);
                });
              }}
            >
              {t.settingsBackupDownload}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
      <AlertDialog open={confirmRestore} onOpenChange={setConfirmRestore}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{t.settingsBackupRestore}</AlertDialogTitle>
            <AlertDialogDescription>{t.settingsBackupRestoreConfirm}</AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t.cancel}</AlertDialogCancel>
            <AlertDialogAction
              onClick={() => {
                setConfirmRestore(false);
                void restore().catch(() => {
                  toast.error(t.settingsBackupRestoreFail);
                  setStatus(t.settingsBackupRestoreFail);
                });
              }}
            >
              {t.settingsBackupRestore}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </>
  );
}
