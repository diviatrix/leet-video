import type { TFn } from "./i18n";
import type { DynamicConfig } from "./types";

interface Props {
  t: TFn;
  value: DynamicConfig;
  onChange: (value: DynamicConfig) => void;
}

export default function DynamicSettings({ t, value, onChange }: Props) {
  return (
    <div className="form-col">
      <label className="field checkbox-field">
        <input
          type="checkbox"
          checked={value.auto}
          onChange={(e) => onChange({ ...value, auto: e.target.checked })}
        />
        <span className="field-label">{t("dynamic.auto")}</span>
        <span className="dim">{t("dynamic.auto_hint")}</span>
      </label>
      <div className="field">
        <span className="field-label">{t("dynamic.mode")}</span>
        <div className="field-row">
          <select
            value={value.mode}
            onChange={(e) =>
              onChange({ ...value, mode: e.target.value as "every_nth" | "keyframes" })
            }
          >
            <option value="every_nth">{t("dynamic.mode_every_nth")}</option>
            <option value="keyframes">{t("dynamic.mode_keyframes")}</option>
          </select>
          {value.mode === "every_nth" && (
            <input
              type="number"
              className="number-input"
              min={1}
              max={600}
              value={value.stride}
              onChange={(e) =>
                onChange({ ...value, stride: Math.min(600, Math.max(1, Number(e.target.value) || 1)) })
              }
            />
          )}
          {value.mode === "every_nth" && <span>{t("dynamic.stride_suffix")}</span>}
        </div>
        <span className="dim">
          {value.mode === "keyframes"
            ? t("dynamic.mode_keyframes_hint")
            : t("dynamic.mode_every_nth_hint")}
        </span>
      </div>
      <label className="field">
        <span className="field-label">{t("dynamic.matrix_size", value.matrix_size)}</span>
        <input
          type="range"
          min={8}
          max={128}
          step={8}
          value={value.matrix_size}
          onChange={(e) => onChange({ ...value, matrix_size: Number(e.target.value) })}
        />
        <span className="dim">{t("dynamic.matrix_size_hint")}</span>
      </label>
    </div>
  );
}
