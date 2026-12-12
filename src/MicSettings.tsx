import { expectArray, reportError } from "./errors";
import { useEffect, useState } from "react";
import { Button, Col, Field, Label, Row, Section, Select, TextInput } from "./ui/kit";
import { useTauriEvent } from "./useTauriEvent";
import { api } from "./api";
import type { TFn } from "./i18n";
import type { AudioDevice, MicConfig, TrackerStatus } from "./types";
interface Props {
  t: TFn;
  mic: MicConfig;
  onChange: (mic: MicConfig) => void;
}
export default function MicSettings({ t, mic, onChange }: Props) {
  const [devices, setDevices] = useState<AudioDevice[]>([]);
  const [level, setLevel] = useState(0);
  const [active, setActive] = useState(false);
  const refresh = () => {
    void api
      .audioDevices()
      .then((v) => setDevices(expectArray(v)))
      .catch((err) => {
      reportError(err);
      setDevices([]);
    });
  };
  useEffect(() => {
    refresh();
  }, []);
  useTauriEvent<TrackerStatus>("tracker-status", (payload) => {
    setLevel(payload.mic_level);
    setActive(payload.mic_active);
  });
  return (
    <Section title={t("mic.title")}>
      <Col>
        <Field variant="check">
          <TextInput checked={mic.enabled} onChange={(e) => onChange({ ...mic, enabled: e.target.checked })}  type="checkbox"/>
          <Label>{t("mic.enable")}</Label>
          <span className="dim">{t("mic.enable_hint")}</span>
        </Field>
        <Field>
          <Label>{t("mic.device")}</Label>
          <Row>
            <Select value={mic.device_id} disabled={!mic.enabled} onChange={(e) => onChange({ ...mic, device_id: e.target.value })}>
              <option value="">{t("mic.device_default")}</option>
              {devices.map((d) => (
                <option key={d.id} value={d.id}>
                  {d.name}
                </option>
              ))}
            </Select>
            <Button onClick={refresh}>
              {t("mic.refresh")}
            </Button>
            {devices.length === 0 && <span className="dim">{t("mic.no_devices")}</span>}
          </Row>
        </Field>
        <Field>
          <Label>{t("mic.level")}</Label>
          <Row>
            <meter className="mic-meter" min={0} max={1} value={level} />
            <span className="dim">
              {mic.enabled && active ? t("mic.listening") : t("mic.off")}
            </span>
          </Row>
        </Field>
      </Col>
    </Section>
  );
}
