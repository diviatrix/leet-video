import { useState } from "react";
import type { TFn } from "./i18n";
import { APM_PRESETS, KEY_ROWS, isKey, type KeyDef } from "./keyboardLayout";
import type { ApmConfig, ApmKeyProfile } from "./types";

interface Props {
  t: TFn;
  apm: ApmConfig;
  onChange: (apm: ApmConfig) => void;
  onClose: () => void;
}

const PROFILE_KEY: Record<ApmKeyProfile, string> = {
  custom: "kb.profile_custom",
  fps: "kb.profile_fps",
  moba: "kb.profile_moba",
};

export default function KeyboardPicker({ t, apm, onChange, onClose }: Props) {
  const [keys, setKeys] = useState<Set<string>>(() => new Set(apm.keys));
  const [profile, setProfile] = useState<ApmKeyProfile>(apm.key_profile);

  const apply = (nextKeys: Set<string>, nextProfile: ApmKeyProfile) => {
    setKeys(nextKeys);
    setProfile(nextProfile);
    onChange({ ...apm, key_profile: nextProfile, keys: [...nextKeys] });
  };

  const onProfile = (p: ApmKeyProfile) => {
    const preset = p === "custom" ? null : APM_PRESETS[p];
    apply(preset ? new Set(preset) : keys, p);
  };

  const toggleKey = (code: string) => {
    const next = new Set(keys);
    if (next.has(code)) next.delete(code);
    else next.add(code);
    apply(next, "custom");
  };

  const keyNode = (key: KeyDef) => {
    const on = keys.has(key.code);
    return (
      <button
        key={key.code}
        type="button"
        className={on ? "key key-on" : "key"}
        style={{
          width: `calc(var(--kb-u) * ${key.w ?? 1} + var(--kb-gap) * ${(key.w ?? 1) - 1})`,
          height: `calc(var(--kb-u) * ${key.h ?? 1} + var(--kb-gap) * ${key.h ? key.h - 1 : 0})`,
        }}
        title={t(on ? "kb.key_on" : "kb.key_off", key.label)}
        onClick={() => toggleKey(key.code)}
      >
        {key.label}
      </button>
    );
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal modal-kb" onClick={(e) => e.stopPropagation()}>
        <h2>{t("kb.title")}</h2>
        <div className="kb-toolbar">
          <label>
            {t("kb.profile")}{" "}
            <select value={profile} onChange={(e) => onProfile(e.target.value as ApmKeyProfile)}>
              {(Object.keys(PROFILE_KEY) as ApmKeyProfile[]).map((p) => (
                <option key={p} value={p}>
                  {t(PROFILE_KEY[p])}
                </option>
              ))}
            </select>
          </label>
          <span className="dim">{t("kb.tracked_count", keys.size)}</span>
          <span className="spacer" />
          <button type="button" onClick={() => apply(new Set(), "custom")}>
            {t("kb.clear_all")}
          </button>
        </div>
        <div className="kb">
          {KEY_ROWS.map((row, i) => (
            <div className="kb-row" key={i}>
              {row.map((item, j) =>
                isKey(item) ? (
                  keyNode(item)
                ) : (
                  <span
                    key={`g${j}`}
                    className="kb-gap"
                    style={{ width: `calc(var(--kb-u) * ${item.gap})` }}
                  />
                ),
              )}
            </div>
          ))}
        </div>
        <div className="modal-actions">
          <button className="primary" onClick={onClose}>
            {t("kb.done")}
          </button>
        </div>
      </div>
    </div>
  );
}
