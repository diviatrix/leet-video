import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "./api";
import type { TFn } from "./i18n";
import WorkProgress from "./WorkProgress";
import type { SttModelStatus } from "./types";

interface Props {
  t: TFn;
}

export default function SttModels({ t }: Props) {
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

  const openModelsDir = () => {
    setError(null);
    api
      .sttModelsDir()
      .then((p) => api.openFolder(p))
      .catch((e) => setError(String(e)));
  };

  return (
    <section>
      <details className="spoiler" open>
        <summary>{t("deps.models")}</summary>
        <div className="form-row">
          <button type="button" onClick={openModelsDir}>
            {t("deps.open_models_dir")}
          </button>
        </div>
        <div className="stt-models">
          {models.map((m) => (
            <div className="stt-model" key={m.id} data-downloaded={m.downloaded || undefined}>
              <span className="stt-model-name">{m.name}</span>
              <span className="stt-model-family dim">{m.family}</span>
              <span className="stt-model-size dim">≈ {m.size_mb} MB</span>
              <span className="stt-model-action">
                {m.id in progress ? null : m.downloaded ? (
                  <button type="button" onClick={() => remove(m.id)}>
                    {t("voice.delete")}
                  </button>
                ) : (
                  <button type="button" onClick={() => download(m.id)}>
                    {t("voice.download")}
                  </button>
                )}
              </span>
              {m.id in progress && (
                <div className="stt-model-progress">
                  <WorkProgress label={`${progress[m.id]}%`} value={progress[m.id]} />
                </div>
              )}
            </div>
          ))}
        </div>
        {error && <div className="bad">{error}</div>}
      </details>
    </section>
  );
}
