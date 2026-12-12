import { reportError } from "./errors";
import { useEffect, useState } from "react";
import { Button, Notice, Row, Section } from "./ui/kit";
import { api } from "./api";
import type { TFn } from "./i18n";
import type { DepsStatus } from "./types";
import SttModels from "./SttModels";

const DEBIAN_FAMILY = ["debian", "ubuntu", "linuxmint", "pop", "elementary", "kali"];
const ARCH_FAMILY = ["arch", "cachyos", "manjaro", "endeavouros", "garuda", "artix"];
const APT_CMD = "sudo apt install ffmpeg";
const PACMAN_CMD = "sudo pacman -S ffmpeg";

export default function DepsPanel({ t }: { t: TFn }) {
  const [deps, setDeps] = useState<DepsStatus | null>(null);
  const [installing, setInstalling] = useState(false);
  const [installed, setInstalled] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [copied, setCopied] = useState<string | null>(null);

  useEffect(() => {
    api.depsStatus().then(setDeps).catch((e) => {
        reportError(e);
        setError(String(e));
      });
  }, []);

  const install = async () => {
    setInstalling(true);
    setError(null);
    await api
      .installFfmpeg()
      .then(async (path) => {
        setInstalled(path);
        const fresh = await api.depsStatus().catch((err) => {
          reportError(err);
          return null;
        });
        if (fresh) setDeps(fresh);
      })
      .catch((e) => {
        setError(String(e));
        reportError(e);
      })
      .finally(() => {
        setInstalling(false);
      });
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
      <Button onClick={() => copy(cmd)}>
        {copied === cmd ? t("help.copied") : t("help.copy")}
      </Button>
    </div>
  );

  const isDebian = deps !== null && DEBIAN_FAMILY.includes(deps.distro);
  const isArch = deps !== null && ARCH_FAMILY.includes(deps.distro);

  return (
    <>
      <Section title={t("deps.title")}>
        {deps?.ffmpeg && <p className="ok">{t("help.ffmpeg_found", deps.ffmpeg_path ?? "")}</p>}
        {deps && !deps.ffmpeg && (
          <>
            <p className="bad">{t("help.ffmpeg_missing")}</p>
            {deps.packaging === "appimage" ? (
              <p>{t("help.appimage_included")}</p>
            ) : deps.os === "windows" ? (
              <Row>
                <span>{t("help.windows_auto")}</span>
                <Button disabled={installing} onClick={() => void install()}>
                  {installing ? t("help.installing") : t("help.install_auto")}
                </Button>
                {installed && <span className="ok">{t("help.installed", installed)}</span>}
              </Row>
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
        {error && <Notice>{error}</Notice>}
      </Section>
      <SttModels t={t} />
    </>
  );
}
