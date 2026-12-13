import { api } from "./api";
import { reportError } from "./errors";
import type { TFn } from "./i18n";
import type { WatermarkConfig } from "./types";
import { Button, Col, Field, Label, Panel, PanelBody, PanelHead, Row, SliderField, Switch, TextInput } from "./ui/kit";

interface Props {
  t: TFn;
  value: WatermarkConfig;
  onChange: (patch: Partial<WatermarkConfig>) => void;
}

export default function WatermarkPanel({ t, value, onChange }: Props) {
  return (
    <Panel>
      <PanelHead>
        <h3>{t("settings.watermark")}</h3>
      </PanelHead>
      <PanelBody>
        <Col>
          <Switch
            checked={value.enabled}
            onChange={(enabled) => onChange({ enabled })}
            label={t("settings.watermark")}
          />
          <span className="dim">{t("settings.watermark_hint")}</span>
          {value.enabled && (
            <>
              <Field>
                <Label>{t("settings.watermark_image")}</Label>
                <Row>
                  <TextInput
                    value={value.image}
                    readOnly
                    placeholder={t("settings.watermark_image")}
                  />
                  <Button
                    onClick={() => {
                      void api.pickFile("image").then((path) => {
                        if (path) onChange({ image: path });
                      }).catch(reportError);
                    }}
                  >
                    {t("settings.watermark_pick")}
                  </Button>
                </Row>
              </Field>
              <SliderField
                label={t("settings.watermark_x", Math.round(value.x * 100))}
                value={Math.round(value.x * 100)}
                min={0}
                max={100}
                step={1}
                onChange={(v) => onChange({ x: v / 100 })}
              />
              <SliderField
                label={t("settings.watermark_y", Math.round(value.y * 100))}
                value={Math.round(value.y * 100)}
                min={0}
                max={100}
                step={1}
                onChange={(v) => onChange({ y: v / 100 })}
              />
              <SliderField
                label={t("settings.watermark_scale", Math.round(value.scale * 100))}
                value={Math.round(value.scale * 100)}
                min={2}
                max={50}
                step={1}
                onChange={(v) => onChange({ scale: v / 100 })}
              />
              <SliderField
                label={t("settings.watermark_opacity", Math.round(value.opacity * 100))}
                value={Math.round(value.opacity * 100)}
                min={0}
                max={100}
                step={1}
                onChange={(v) => onChange({ opacity: v / 100 })}
              />
            </>
          )}
        </Col>
      </PanelBody>
    </Panel>
  );
}
