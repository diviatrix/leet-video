import type { TFn } from "../i18n";
import type { ObsConfig } from "../types";
import { NumberField, TextField } from "./fields";

interface Props {
  t: TFn;
  obs: ObsConfig;
  onChange: (obs: ObsConfig) => void;
}

export default function ObsFields({ t, obs, onChange }: Props) {
  return (
    <div className="field-row">
      <TextField
        label={t("settings.host")}
        value={obs.host}
        onChange={(host) => onChange({ ...obs, host })}
      />
      <NumberField
        label={t("settings.port")}
        value={obs.port}
        onChange={(port) => onChange({ ...obs, port: port || 4455 })}
      />
      <TextField
        label={t("settings.password")}
        type="password"
        value={obs.password}
        onChange={(password) => onChange({ ...obs, password })}
      />
    </div>
  );
}
