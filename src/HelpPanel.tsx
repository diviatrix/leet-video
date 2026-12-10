import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "./api";
import type { TFn } from "./i18n";
import type { UpdateChannel, UpdateInfo } from "./types";

export default function HelpPanel({ t }: { t: TFn }) {
  const [version, setVersion] = useState("");
  const [channel, setChannel] = useState<UpdateChannel>("release");
  const [latest, setLatest] = useState<UpdateInfo | null>(null);
  const [checking, setChecking] = useState(false);
  const [installing, setInstalling] = useState(false);
  const [percent, setPercent] = useState(0);
  const [error, setError] = useState<string | null>(null);

  const check = () => {
    setChecking(true);
    setError(null);
    api
      .updateCheck()
      .then((info) => {
        setLatest(info);
        setChecking(false);
      })
      .catch((e) => {
        setError(String(e));
        setChecking(false);
      });
  };

  const changeChannel = (ch: UpdateChannel) => {
    if (ch === channel) return;
    setError(null);
    api
      .updateSetChannel(ch)
      .then(() => {
        setChannel(ch);
        check();
      })
      .catch((e) => {
        setError(String(e));
        void api
          .getConfig()
          .then((c) => setChannel(c.update.channel))
          .catch(() => {});
      });
  };

  const install = () => {
    if (!latest) return;
    setInstalling(true);
    setPercent(0);
    setError(null);
    api.updateInstall(latest.version).catch((e) => {
      setInstalling(false);
      setError(String(e));
    });
  };

  useEffect(() => {
    api.appVersion().then(setVersion).catch(() => {});
    api
      .getConfig()
      .then((c) => setChannel(c.update.channel))
      .catch(() => {});
    check();
  }, []);

  useEffect(() => {
    const un = listen<{ percent: number }>("update-progress", (e) =>
      setPercent(e.payload.percent),
    );
    return () => {
      void un.then((f) => f());
    };
  }, []);

  return (
    <section>
      <h3>{t("help.title")}</h3>
      {version && <p>{t("help.version", version)}</p>}
      <div className="field">
        <span className="field-label">{t("help.channel")}</span>
        <div className="field-row">
          <label className="radio-field">
            <input
              type="radio"
              name="update-channel"
              checked={channel === "release"}
              onChange={() => changeChannel("release")}
            />
            {t("help.channel_release")}
          </label>
          <label className="radio-field">
            <input
              type="radio"
              name="update-channel"
              checked={channel === "beta"}
              onChange={() => changeChannel("beta")}
            />
            {t("help.channel_beta")}
          </label>
        </div>
        <span className="dim">{t("help.channel_hint")}</span>
      </div>
      <div className="form-row">
        {checking ? (
          <span className="dim">{t("help.update_checking")}</span>
        ) : latest ? (
          <>
            <span className="ok">{t("help.update_available", latest.version)}</span>
            <button type="button" disabled={installing} onClick={install}>
              {installing ? t("help.updating", String(percent)) : t("help.update_button")}
            </button>
          </>
        ) : (
          <span className="dim">{t("help.up_to_date")}</span>
        )}
      </div>
      {error && <div className="bad">{error}</div>}
      <p className="dim">{t("help.obs_hint")}</p>
    </section>
  );
}
