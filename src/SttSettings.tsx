import { useEffect, useState } from "react";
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
    api.sttModels().then(setModels).catch(() => setModels([]));
  }, []);

  const downloaded = models.filter((m) => m.downloaded);

  return (
    <section>
      <h3>{t("voice.recognition")}</h3>
      <div className="form-col">
        <div className="field">
          <span className="field-label">{t("voice.engine")}</span>
          <div className="field-row">
            {ENGINES.map((id) => (
              <label className="radio-field" key={id}>
                <input
                  type="radio"
                  name="stt-engine"
                  checked={stt.engine === id}
                  onChange={() => onChange({ ...stt, engine: id })}
                />
                {t(`voice.engine_${id}`)}
              </label>
            ))}
          </div>
        </div>
        <div className="field-row">
          <label className="field">
            <span className="field-label">{t("voice.language")}</span>
            <select
              value={stt.language || "auto"}
              onChange={(e) => onChange({ ...stt, language: e.target.value })}
            >
              {LANGUAGES.map((l) => (
                <option key={l.code} value={l.code}>
                  {l.code === "auto" ? t("lang.auto") : l.label}
                </option>
              ))}
            </select>
          </label>
          <label className="field">
            <span className="field-label">{t("voice.pause")}</span>
            <input
              type="number"
              min="0.2"
              max="10"
              step="0.1"
              value={stt.pause_secs ?? 1.2}
              onChange={(e) => onChange({ ...stt, pause_secs: Number(e.target.value) || 1.2 })}
            />
          </label>
        </div>
        {stt.engine === "local" && (
          <>
            <div className="dim">{t("voice.local_hint")}</div>
            {downloaded.length === 0 ? (
              <div className="dim">{t("voice.no_models")}</div>
            ) : (
              <div className="stt-models">
                {downloaded.map((m) => (
                  <div className="stt-model" key={m.id} data-downloaded={m.downloaded || undefined}>
                    <label className="radio-field">
                      <input
                        type="radio"
                        name="stt-model"
                        checked={stt.model === m.id}
                        onChange={() => onChange({ ...stt, model: m.id })}
                      />
                      <span>{m.name}</span>
                      <span className="dim">{m.family}</span>
                      <span className="dim">≈ {m.size_mb} MB</span>
                    </label>
                  </div>
                ))}
              </div>
            )}
          </>
        )}
        {stt.engine === "ai" && (
          <>
            <div className="field">
              <span className="field-label">{t("settings.ai_transcribe_model")}</span>
              <div className="field-row">
                <ModelPicker
                  t={t}
                  value={transcribeModel}
                  models={aiModels.filter((m) => m.stt)}
                  onChange={onTranscribeModelChange}
                />
                <button type="button" onClick={onLoadModels}>
                  {t("settings.ai_load_models")}
                </button>
              </div>
            </div>
            <div className="dim">{t("voice.engine_ai_hint")}</div>
            {aiHint && <div className="dim">{aiHint}</div>}
          </>
        )}
      </div>
    </section>
  );
}
