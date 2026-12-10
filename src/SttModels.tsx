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

  return (
    <section>
      <h3>{t("deps.models")}</h3>
      <div className="stt-models">
        {models.map((m) => (
          <div className="stt-model" key={m.id} data-downloaded={m.downloaded || undefined}>
            <span>{m.name}</span>
            <span className="dim">{m.family}</span>
            <span className="dim">≈ {m.size_mb} MB</span>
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
      {error && <div className="bad">{error}</div>}
    </section>
  );
}
