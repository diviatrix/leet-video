import { useState } from "react";
import type { TFn } from "./i18n";
import KeyboardPicker from "./KeyboardPicker";
import { APM_PRESETS } from "./keyboardLayout";
import type { ApmConfig, ApmKeyProfile } from "./types";
interface Props {
  t: TFn;
  apm: ApmConfig;
  onChange: (apm: ApmConfig) => void;
}
const PROFILE_NAME: Record<ApmKeyProfile, string> = {
  custom: "apm.profile_custom",
  fps: "apm.profile_fps",
  moba: "apm.profile_moba",
};
const PROFILE_KEY: Record<ApmKeyProfile, string> = {
  custom: "kb.profile_custom",
  fps: "kb.profile_fps",
  moba: "kb.profile_moba",
};
export default function ApmSettings({ t, apm, onChange }: Props) {
  const [pickerOpen, setPickerOpen] = useState(false);
  const [newApp, setNewApp] = useState("");
  const addApp = () => {
    const name = newApp.trim();
    if (!name) return;
    if (apm.excluded_apps.some((a) => a.toLowerCase() === name.toLowerCase())) return;
    onChange({ ...apm, excluded_apps: [...apm.excluded_apps, name] });
    setNewApp("");
  };
  const onProfile = (p: ApmKeyProfile) => {
    const preset = p === "custom" ? null : APM_PRESETS[p];
    onChange({ ...apm, key_profile: p, keys: preset ? [...preset] : apm.keys });
  };
  return (
    <section>
      <h3>{t("apm.title")}</h3>
      <div className="form-col">
        <div className="form-row">
          <label className="switch">
            <input
              type="checkbox"
              checked={apm.keyboard}
              onChange={(e) => onChange({ ...apm, keyboard: e.target.checked })}
            />
            <span className="switch-track" />
            {t("apm.keyboard")}
          </label>
          <label className="switch">
            <input
              type="checkbox"
              checked={apm.mouse}
              onChange={(e) => onChange({ ...apm, mouse: e.target.checked })}
            />
            <span className="switch-track" />
            {t("apm.mouse")}
          </label>
        </div>
      </div>
      <h3>{t("apm.excluded")}</h3>
      <div className="form-col">
        <span className="dim">{t("apm.excluded_hint")}</span>
        <table className="app-table">
          <tbody>
            {apm.excluded_apps.map((app, i) => (
              <tr key={`${app}-${i}`}>
                <td>{app}</td>
                <td className="cell-btn">
                  <button
                    type="button"
                    className="icon-btn"
                    title={t("apm.remove")}
                    onClick={() =>
                      onChange({ ...apm, excluded_apps: apm.excluded_apps.filter((_, j) => j !== i) })
                    }
                  >
                    ✕
                  </button>
                </td>
              </tr>
            ))}
            {apm.excluded_apps.length === 0 && (
              <tr>
                <td className="dim">{t("apm.empty_list")}</td>
                <td />
              </tr>
            )}
          </tbody>
        </table>
        <div className="field-row">
          <input
            placeholder={t("app_placeholder")}
            value={newApp}
            onChange={(e) => setNewApp(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") addApp();
            }}
          />
          <button type="button" onClick={addApp}>
            {t("apm.add")}
          </button>
        </div>
      </div>
      <h3>{t("apm.keys")}</h3>
      <div className="form-col">
        <div className="field-row">
          <label className="inline-field">
            {t("kb.profile")}{" "}
            <select value={apm.key_profile} onChange={(e) => onProfile(e.target.value as ApmKeyProfile)}>
              {(Object.keys(PROFILE_KEY) as ApmKeyProfile[]).map((p) => (
                <option key={p} value={p}>
                  {t(PROFILE_KEY[p])}
                </option>
              ))}
            </select>
          </label>
          <button type="button" onClick={() => setPickerOpen(true)}>
            {t("apm.keys_button")}
          </button>
          <span className="dim">
            {t("apm.keys_summary", t(PROFILE_NAME[apm.key_profile]), apm.keys.length)}
          </span>
        </div>
        <span className="dim">{t("apm.mouse_hint")}</span>
      </div>
      {pickerOpen && (
        <KeyboardPicker
          t={t}
          apm={apm}
          onChange={onChange}
          onClose={() => setPickerOpen(false)}
        />
      )}
    </section>
  );
}
