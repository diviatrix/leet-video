// Окно выбора клавиш APM: полная 104-клавишная клавиатура, где тоггл каждой
// клавиши включает/выключает её трекинг. Подсвечена — трекинг включён, не
// подсвечена — выключен. Профили (fps/moba) — готовые наборы, «custom» — набор
// пользователя; любая ручная правка переводит профиль в «custom».
import { useState } from "react";
import { APM_PRESETS, KEY_ROWS, isKey, type KeyDef } from "./keyboardLayout";
import type { ApmConfig, ApmKeyProfile } from "./types";

interface Props {
  apm: ApmConfig;
  onChange: (apm: ApmConfig) => void;
  onClose: () => void;
}

const PROFILE_LABEL: Record<ApmKeyProfile, string> = {
  custom: "кастомный",
  fps: "FPS — WASD, Ctrl, Shift, Space, Tab, E, F",
  moba: "MOBA — QWERTASFG, Alt, Ctrl, Space, Tab",
};

export default function KeyboardPicker({ apm, onChange, onClose }: Props) {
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
        title={`${key.label} — ${on ? "трекается" : "не трекается"}`}
        onClick={() => toggleKey(key.code)}
      >
        {key.label}
      </button>
    );
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal modal-kb" onClick={(e) => e.stopPropagation()}>
        <h2>Клавиши APM</h2>
        <div className="kb-toolbar">
          <label>
            профиль{" "}
            <select value={profile} onChange={(e) => onProfile(e.target.value as ApmKeyProfile)}>
              {(Object.keys(PROFILE_LABEL) as ApmKeyProfile[]).map((p) => (
                <option key={p} value={p}>
                  {PROFILE_LABEL[p]}
                </option>
              ))}
            </select>
          </label>
          <span className="dim">{keys.size} клавиш отслеживается</span>
          <span className="spacer" />
          <button type="button" onClick={() => apply(new Set(), "custom")}>
            Снять все
          </button>
        </div>
        <div className="kb">
          {KEY_ROWS.map((row, i) => (
            <div className="kb-row" key={i}>
              {row.map((item, j) =>
                isKey(item) ? (
                  keyNode(item)
                ) : (
                  <span key={`g${j}`} className="kb-gap" style={{ width: `calc(var(--kb-u) * ${item.gap})` }} />
                ),
              )}
            </div>
          ))}
        </div>
        <div className="modal-actions">
          <button className="primary" onClick={onClose}>
            Готово
          </button>
        </div>
      </div>
    </div>
  );
}
