import type { TFn } from "./i18n";
import { Col, Field, Label, Row, Select, TextInput } from "./ui/kit";
import type { DynamicConfig } from "./types";

interface Props {
  t: TFn;
  value: DynamicConfig;
  onChange: (value: DynamicConfig) => void;
}

export default function DynamicSettings({ t, value, onChange }: Props) {
  return (
    <Col>
      <Field variant="check">
        <TextInput checked={value.auto} onChange={(e) => onChange({ ...value, auto: e.target.checked })}  type="checkbox"/>
        <Label>{t("dynamic.auto")}</Label>
        <span className="dim">{t("dynamic.auto_hint")}</span>
      </Field>
      <Field>
        <Label>{t("dynamic.mode")}</Label>
        <Row>
          <Select value={value.mode} onChange={(e) =>
              onChange({ ...value, mode: e.target.value as "every_nth" | "keyframes" })
            }>
            <option value="every_nth">{t("dynamic.mode_every_nth")}</option>
            <option value="keyframes">{t("dynamic.mode_keyframes")}</option>
          </Select>
          {value.mode === "every_nth" && (
            <TextInput min={1} max={600} value={value.stride} onChange={(e) =>
                onChange({ ...value, stride: Math.min(600, Math.max(1, Number(e.target.value) || 1)) })
              }  type="number"/>
          )}
          {value.mode === "every_nth" && <span>{t("dynamic.stride_suffix")}</span>}
        </Row>
        <span className="dim">
          {value.mode === "keyframes"
            ? t("dynamic.mode_keyframes_hint")
            : t("dynamic.mode_every_nth_hint")}
        </span>
      </Field>
      <Field>
        <Label>{t("dynamic.matrix_size", value.matrix_size)}</Label>
        <TextInput min={8} max={128} step={8} value={value.matrix_size} onChange={(e) => onChange({ ...value, matrix_size: Number(e.target.value) })}  type="range"/>
        <span className="dim">{t("dynamic.matrix_size_hint")}</span>
      </Field>
    </Col>
  );
}
