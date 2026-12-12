import { expectArray, reportError } from "./errors";
import { useEffect, useState } from "react";
import { Button, Notice, Row, Section } from "./ui/kit";
import { useTauriEvent } from "./useTauriEvent";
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
    api.sttModels().then((v) => setModels(expectArray(v))).catch((err) => {
      reportError(err);
      setModels([]);
    });
  }, []);

  useTauriEvent<{ id: string; received: number; total: number }>("stt-download", (payload) => {
    setProgress((p) => ({
      ...p,
      [payload.id]:
        payload.total > 0
          ? Math.min(100, Math.round((payload.received / payload.total) * 100))
          : 0,
    }));
  });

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
      .then((v) => setModels(expectArray(v)))
      .catch((e) => {
        reportError(e);
        setError(String(e));
      });
  };

  const openModelsDir = () => {
    setError(null);
    api
      .sttModelsDir()
      .then((p) => api.openFolder(p))
      .catch((e) => {
        reportError(e);
        setError(String(e));
      });
  };

  return (
    <Section>
      <details className="spoiler" open>
        <summary>{t("deps.models")}</summary>
        <Row>
          <Button onClick={openModelsDir}>
            {t("deps.open_models_dir")}
          </Button>
        </Row>
        <div className="stt-models">
          {models.map((m) => (
            <div className="stt-model" key={m.id} data-downloaded={m.downloaded || undefined}>
              <span className="stt-model-name">{m.name}</span>
              <span className="stt-model-family dim">{m.family}</span>
              <span className="stt-model-size dim">≈ {m.size_mb} MB</span>
              <span className="stt-model-action">
                {m.id in progress ? null : m.downloaded ? (
                  <Button onClick={() => remove(m.id)}>
                    {t("voice.delete")}
                  </Button>
                ) : (
                  <Button onClick={() => download(m.id)}>
                    {t("voice.download")}
                  </Button>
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
        {error && <Notice>{error}</Notice>}
      </details>
    </Section>
  );
}
