import { reportError } from "./errors";
import { useState } from "react";
import { Button, Notice, Panel, Row } from "./ui/kit";
import { useTauriEvent } from "./useTauriEvent";
import { api } from "./api";
import type { TFn } from "./i18n";
import WorkProgress from "./WorkProgress";
import { fmtShort } from "./time";
import type { HighlightItem, HighlightProgress } from "./types";

interface Props {
  t: TFn;
  timelinePath: string;
  videoPath: string;
  currentTime: number;
  items: HighlightItem[];
  aiUsed: boolean;
  onPickPhrase: (start: number, end: number) => void;
  onAddMarker: (t: number) => void;
  onChanged: (items: HighlightItem[], aiUsed: boolean) => void;
}

export default function HighlightsPanel({
  t,
  timelinePath,
  videoPath,
  currentTime,
  items,
  aiUsed,
  onPickPhrase,
  onAddMarker,
  onChanged,
}: Props) {
  const [busy, setBusy] = useState(false);
  const [stage, setStage] = useState<HighlightProgress | null>(null);
  const [error, setError] = useState<string | null>(null);

  useTauriEvent<HighlightProgress>("highlight-progress", (payload) => {
    setStage(payload);
  });

  const generate = async () => {
    setBusy(true);
    setError(null);
    setStage(null);
    await api
      .highlightsGenerate(videoPath, timelinePath)
      .then((h) => {
        onChanged(h.items, h.aiUsed);
      })
      .catch((e) => {
        setError(String(e));
        reportError(e);
      })
      .finally(() => {
        setBusy(false);
        setStage(null);
      });
  };

  return (
    <Panel>
      <h3>{t("highlights.title")}</h3>
      <Row>
        <Button onClick={generate} disabled={busy}>
          {t("highlights.generate")}
        </Button>
        {busy && (
          <Button onClick={() => api.highlightsCancel()}>
            {t("highlights.cancel")}
          </Button>
        )}
      </Row>
      {busy && stage && <WorkProgress label={stageLabel(stage.stage, t)} value={stage.percent} />}
      {error && <Notice>{error}</Notice>}
      {!busy && items.length === 0 && <div className="dim">{t("highlights.empty")}</div>}
      {items.length > 0 && (
        <>
          <div className="dim">{aiUsed ? t("highlights.ai_used") : t("highlights.signal_only")}</div>
          <div className="transcript-list">
            {items.map((h, i) => (
              <div className="hl-row" key={`${h.start}-${i}`}>
                <Button className="transcript-row" data-current={(h.start <= currentTime && currentTime < h.end) || undefined} onClick={() => onPickPhrase(h.start, h.end)}>
                  <span className="transcript-time">{fmtShort(h.start)}</span>
                  <span>{h.reason}</span>
                  <span className="dim">{Math.round(h.score * 100)}%</span>
                </Button>
                <Button title={t("highlights.marker")} onClick={() => onAddMarker(h.start)}>
                  🚩
                </Button>
                <Button title={t("highlights.delete")} onClick={() => {
                  if (!videoPath) return;
                  void api
                    .highlightsDelete(videoPath, h.start)
                    .then(() => api.loadHighlights(videoPath))
                    .then((fresh) => onChanged(fresh.items, fresh.aiUsed))
                    .catch((e) => {
                      reportError(e);
                      setError(String(e));
                    });
                  }}>
                  🗑
                </Button>
              </div>
            ))}
          </div>
        </>
      )}
    </Panel>
  );
}

function stageLabel(stage: string, t: TFn): string {
  const key = `highlights.stage_${stage}`;
  const label = t(key);
  return label === key ? stage : label;
}
