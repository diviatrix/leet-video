import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "./api";
import type { TFn } from "./i18n";
import { LANGUAGES } from "./languages";
import WorkProgress from "./WorkProgress";
import type { SttConfig, SttEngine, SttModelStatus } from "./types";

interface Props {
  t: TFn;
  stt: SttConfig;
  onChange: (stt: SttConfig) => void;
}

const ENGINES: SttEngine[] = ["none", "local", "ai"];

export default function SttSettings({ t, stt, onChange }: Props) {
  const [models, setModels] = useState<SttModelStatus[]>([]);
  const [progress, setProgress] = useState<Record<string, number>>({});
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api.sttModels().then(setModels).catch(() => setModels([]));
  }, []);

  useEffect(() => {
    const un = listen<{ id: string; received: number; total: number }>("stt-download", (e) => {
      setProgress((p) => ({
        ...p,
        [e.payload.id]:
          e.payload.total > 0 ? Math.round((e.payload.received / e.payload.total) * 100) : 0,
      }));
    });
    return () => {
      void un.then((f) => f());
    };
  }, []);

  const clearProgress = (id: string) => {
    setProgress((p) => {
      const next = { ...p };
      delete next[id];
      return next;
    });
  };

  const download = (id: string) => {
    setError(null);
    setProgress((p) => ({ ...p, [id]: 0 }));
    api
      .sttDownload(id)
      .then(() => api.sttModels())
      .then((m) => {
        setModels(m);
        clearProgress(id);
      })
      .catch((e) => {
        setError(String(e));
        clearProgress(id);
      });
  };

  const remove = (id: string) => {
    setError(null);
    api
      .sttDelete(id)
      .then(() => api.sttModels())
      .then(setModels)
      .catch((e) => setError(String(e)));
  };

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
      </div>
      {stt.engine === "local" && (
        <>
          <div className="dim">{t("voice.local_hint")}</div>
          <div className="stt-models">
            {models.map((m) => (
              <div className="stt-model" key={m.id} data-downloaded={m.downloaded || undefined}>
                <label>
                  <input
                    type="radio"
                    name="stt-model"
                    checked={stt.model === m.id}
                    disabled={!m.downloaded}
                    onChange={() => onChange({ ...stt, model: m.id })}
                  />
                  <span>{m.name}</span>
                  <span className="dim">{m.family}</span>
                  <span className="dim">≈ {m.size_mb} MB</span>
                </label>
                {m.id in progress ? (
                  <WorkProgress label={`${progress[m.id]}%`} value={progress[m.id]} />
                ) : m.downloaded ? (
                  <button type="button" onClick={() => remove(m.id)}>
                    {t("voice.delete")}
                  </button>
                ) : (
                  <button type="button" onClick={() => download(m.id)}>
                    {t("voice.download")}
                  </button>
                )}
              </div>
            ))}
          </div>
        </>
      )}
      {error && <div className="bad">{error}</div>}
    </section>
  );
}
