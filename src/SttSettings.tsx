import { useEffect, useState } from "react";
import { api } from "./api";
import type { TFn } from "./i18n";
import { LANGUAGES } from "./languages";
import type { SttConfig, SttEngine, SttModelStatus } from "./types";

interface Props {
  t: TFn;
  stt: SttConfig;
  onChange: (stt: SttConfig) => void;
}

const ENGINES: SttEngine[] = ["none", "local", "ai"];

export default function SttSettings({ t, stt, onChange }: Props) {
  const [models, setModels] = useState<SttModelStatus[]>([]);

  useEffect(() => {
    api.sttModels().then(setModels).catch(() => setModels([]));
  }, []);

  return (
    <section>
      <h3>{t("voice.recognition")}</h3>
      <div className="form-row">
        {ENGINES.map((id) => (
          <label key={id}>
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
      {stt.engine === "ai" && <div className="dim">{t("voice.engine_ai_hint")}</div>}
      <div className="form-row">
        <label>
          {t("voice.language")}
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
        <label>
          {t("voice.pause")}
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
          {models.every((m) => !m.downloaded) && <div className="dim">{t("voice.no_models")}</div>}
          <div className="stt-models">
            {models
              .filter((m) => m.downloaded)
              .map((m) => (
                <div className="stt-model" key={m.id} data-downloaded={m.downloaded || undefined}>
                  <label>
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
        </>
      )}
    </section>
  );
}
