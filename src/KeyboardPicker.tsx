import { useState } from "react";
import { Button, Field, Select } from "./ui/kit";
import type { TFn } from "./i18n";
import { APM_PRESETS, KEY_ROWS, isKey, type KeyDef } from "./keyboardLayout";
import type { ApmConfig, ApmKeyProfile } from "./types";
import Modal from "./ui/Modal";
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
      <Button className="key" key={key.code} data-on={on || undefined} data-w={Math.round((key.w ?? 1) * 100)} data-h={Math.round((key.h ?? 1) * 100)} title={t(on ? "kb.key_on" : "kb.key_off", key.label)} onClick={() => toggleKey(key.code)}>
        {key.label}
      </Button>
    );
  };
  return (
    <Modal title={t("kb.title")} className="modal-kb" backdropCloses onClose={onClose}>
        <div className="kb-toolbar">
          <Field variant="inline">
            {t("kb.profile")}{" "}
            <Select value={profile} onChange={(e) => onProfile(e.target.value as ApmKeyProfile)}>
              {(Object.keys(PROFILE_KEY) as ApmKeyProfile[]).map((p) => (
                <option key={p} value={p}>
                  {t(PROFILE_KEY[p])}
                </option>
              ))}
            </Select>
          </Field>
          <span className="dim">{t("kb.tracked_count", keys.size)}</span>
          <span className="spacer" />
          <Button onClick={() => apply(new Set(), "custom")}>
            {t("kb.clear_all")}
          </Button>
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
                    data-gap={Math.round(item.gap * 100)}
                  />
                ),
              )}
            </div>
          ))}
        </div>
        <div className="modal-actions">
          <Button variant="primary" onClick={onClose}>
            {t("kb.done")}
          </Button>
        </div>
    </Modal>
  );
}
