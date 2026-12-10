import { useEffect, useState } from "react";
import { api } from "./api";
import type { TFn } from "./i18n";

export default function HelpPanel({ t }: { t: TFn }) {
  const [version, setVersion] = useState("");

  useEffect(() => {
    api.appVersion().then(setVersion).catch(() => {});
  }, []);

  return (
    <section>
      <h3>{t("help.title")}</h3>
      {version && <p>{t("help.version", version)}</p>}
      <p className="dim">{t("help.obs_hint")}</p>
    </section>
  );
}
