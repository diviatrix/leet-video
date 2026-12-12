import { expectArray, reportError } from "./errors";
import { useEffect, useState } from "react";
import { Button, Col, Field, Label, Row, Section, Select, TextInput } from "./ui/kit";
import { api } from "./api";
import type { TFn } from "./i18n";
import { LANGUAGES } from "./languages";
import ModelPicker from "./ModelPicker";
import type { AiModel, SttConfig, SttEngine, SttModelStatus } from "./types";

interface Props {
  t: TFn;
  stt: SttConfig;
  onChange: (stt: SttConfig) => void;
  aiModels: AiModel[];
  onLoadModels: () => void;
  aiHint: string | null;
  transcribeModel: string;
  onTranscribeModelChange: (model: string) => void;
}

const ENGINES: SttEngine[] = ["none", "local", "ai"];

export default function SttSettings({
  t,
  stt,
  onChange,
  aiModels,
  onLoadModels,
  aiHint,
  transcribeModel,
  onTranscribeModelChange,
}: Props) {
  const [models, setModels] = useState<SttModelStatus[]>([]);

  useEffect(() => {
    api.sttModels().then((v) => setModels(expectArray(v))).catch((err) => {
      reportError(err);
      setModels([]);
    });
  }, []);

  const downloaded = models.filter((m) => m.downloaded);

  return (
    <Section title={t("voice.recognition")}>
      <Col>
        <Field>
          <Label>{t("voice.engine")}</Label>
          <Row>
            {ENGINES.map((id) => (
              <Field variant="radio" key={id}>
                <TextInput name="stt-engine" checked={stt.engine === id} onChange={() => onChange({ ...stt, engine: id })}  type="radio"/>
                {t(`voice.engine_${id}`)}
              </Field>
            ))}
          </Row>
        </Field>
        <Row>
          <Field>
            <Label>{t("voice.language")}</Label>
            <Select value={stt.language || "auto"} onChange={(e) => onChange({ ...stt, language: e.target.value })}>
              {LANGUAGES.map((l) => (
                <option key={l.code} value={l.code}>
                  {l.code === "auto" ? t("lang.auto") : l.label}
                </option>
              ))}
            </Select>
          </Field>
          <Field>
            <Label>{t("voice.pause")}</Label>
            <TextInput min="0.2" max="10" step="0.1" value={stt.pause_secs ?? 1.2} onChange={(e) => onChange({ ...stt, pause_secs: Number(e.target.value) || 1.2 })}  type="number"/>
          </Field>
        </Row>
        {stt.engine === "local" && (
          <>
            <div className="dim">{t("voice.local_hint")}</div>
            {downloaded.length === 0 ? (
              <div className="dim">{t("voice.no_models")}</div>
            ) : (
              <div className="stt-models">
                {downloaded.map((m) => (
                  <div className="stt-model" key={m.id} data-downloaded={m.downloaded || undefined}>
                    <Field variant="radio">
                      <TextInput name="stt-model" checked={stt.model === m.id} onChange={() => onChange({ ...stt, model: m.id })}  type="radio"/>
                      <span>{m.name}</span>
                      <span className="dim">{m.family}</span>
                      <span className="dim">≈ {m.size_mb} MB</span>
                    </Field>
                  </div>
                ))}
              </div>
            )}
          </>
        )}
        {stt.engine === "ai" && (
          <>
            <Field>
              <Label>{t("settings.ai_transcribe_model")}</Label>
              <Row>
                <ModelPicker
                  t={t}
                  value={transcribeModel}
                  models={aiModels.filter((m) => m.stt)}
                  onChange={onTranscribeModelChange}
                />
                <Button onClick={onLoadModels}>
                  {t("settings.ai_load_models")}
                </Button>
              </Row>
            </Field>
            <div className="dim">{t("voice.engine_ai_hint")}</div>
            {aiHint && <div className="dim">{aiHint}</div>}
          </>
        )}
      </Col>
    </Section>
  );
}
