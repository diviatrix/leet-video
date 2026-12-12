import { useEffect, useState } from "react";
import { Button, Field, Label, Notice, Row, Section, TextInput } from "./ui/kit";
import { useTauriEvent } from "./useTauriEvent";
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
          .catch(reportError);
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
    api.appVersion().then(setVersion).catch(reportError);
    api
      .getConfig()
      .then((c) => setChannel(c.update.channel))
      .catch(reportError);
    check();
  }, []);

  useTauriEvent<{ percent: number }>("update-progress", (payload) => setPercent(payload.percent));

  return (
    <Section title={t("help.title")}>
      {version && <p>{t("help.version", version)}</p>}
      <Field>
        <Label>{t("help.channel")}</Label>
        <Row>
          <Field variant="radio">
            <TextInput name="update-channel" checked={channel === "release"} onChange={() => changeChannel("release")}  type="radio"/>
            {t("help.channel_release")}
          </Field>
          <Field variant="radio">
            <TextInput name="update-channel" checked={channel === "beta"} onChange={() => changeChannel("beta")}  type="radio"/>
            {t("help.channel_beta")}
          </Field>
        </Row>
        <span className="dim">{t("help.channel_hint")}</span>
      </Field>
      <Row>
        {checking ? (
          <span className="dim">{t("help.update_checking")}</span>
        ) : latest ? (
          <>
            <span className="ok">{t("help.update_available", latest.version)}</span>
            <Button disabled={installing} onClick={install}>
              {installing ? t("help.updating", String(percent)) : t("help.update_button")}
            </Button>
          </>
        ) : (
          <span className="dim">{t("help.up_to_date")}</span>
        )}
      </Row>
      {error && <Notice>{error}</Notice>}
      <p className="dim">{t("help.obs_hint")}</p>
    </Section>
  );
}
