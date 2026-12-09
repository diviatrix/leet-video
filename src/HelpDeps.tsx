import { useEffect, useState } from "react";
import { api } from "./api";
import type { TFn } from "./i18n";
import type { DepsStatus } from "./types";

interface Props {
  t: TFn;
  onClose: () => void;
}

const DEBIAN_FAMILY = ["debian", "ubuntu", "linuxmint", "pop", "elementary", "kali"];
const ARCH_FAMILY = ["arch", "cachyos", "manjaro", "endeavouros", "garuda", "artix"];
const APT_CMD = "sudo apt install ffmpeg";
const PACMAN_CMD = "sudo pacman -S ffmpeg";

export default function HelpDeps({ t, onClose }: Props) {
  const [deps, setDeps] = useState<DepsStatus | null>(null);
  const [installing, setInstalling] = useState(false);
  const [installed, setInstalled] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [copied, setCopied] = useState<string | null>(null);
  const [version, setVersion] = useState<string>("");

  useEffect(() => {
    api.depsStatus().then(setDeps).catch((e) => setError(String(e)));
    api.appVersion().then(setVersion).catch(() => {});
  }, []);

  const install = async () => {
    setInstalling(true);
    setError(null);
    try {
      const path = await api.installFfmpeg();
      setInstalled(path);
      const fresh = await api.depsStatus().catch(() => null);
      if (fresh) setDeps(fresh);
    } catch (e) {
      setError(t("help.install_failed", String(e)));
    } finally {
      setInstalling(false);
    }
  };

  const copy = (cmd: string) => {
    void navigator.clipboard.writeText(cmd).then(() => {
      setCopied(cmd);
      setTimeout(() => setCopied(null), 1500);
    });
  };

  const cmdRow = (cmd: string) => (
    <div className="cmd-row">
      <code>{cmd}</code>
      <button type="button" onClick={() => copy(cmd)}>
        {copied === cmd ? t("help.copied") : t("help.copy")}
      </button>
    </div>
  );

  const isDebian = deps !== null && DEBIAN_FAMILY.includes(deps.distro);
  const isArch = deps !== null && ARCH_FAMILY.includes(deps.distro);

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal" onClick={(e) => e.stopPropagation()}>
        <h2>{t("help.title")}</h2>
        {version && <p>{t("help.version", version)}</p>}
        <h3>{t("help.deps")}</h3>
        {deps?.ffmpeg && <p className="ok">{t("help.ffmpeg_found", deps.ffmpeg_path ?? "")}</p>}
        {deps && !deps.ffmpeg && (
          <>
            <p className="bad">{t("help.ffmpeg_missing")}</p>
            {deps.packaging === "appimage" ? (
              <p>{t("help.appimage_included")}</p>
            ) : deps.os === "windows" ? (
              <div className="form-row">
                <span>{t("help.windows_auto")}</span>
                <button type="button" disabled={installing} onClick={() => void install()}>
                  {installing ? t("help.installing") : t("help.install_auto")}
                </button>
                {installed && <span className="ok">{t("help.installed", installed)}</span>}
              </div>
            ) : (
              <>
                {(!deps.distro || isDebian) && (
                  <>
                    <p className="dim">{t("help.debian_hint")}</p>
                    {cmdRow(APT_CMD)}
                  </>
                )}
                {(!deps.distro || isArch) && (
                  <>
                    <p className="dim">{t("help.arch_hint")}</p>
                    {cmdRow(PACMAN_CMD)}
                  </>
                )}
              </>
            )}
          </>
        )}
        {error && <div className="bad">{error}</div>}
        <p className="dim">{t("help.obs_hint")}</p>
        <div className="modal-actions">
          <button className="primary" onClick={onClose}>
            {t("help.close")}
          </button>
        </div>
      </div>
    </div>
  );
}
