import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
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
  onPickPhrase: (start: number, end: number) => void;
  onAddMarker: (t: number) => void;
  onChanged: (items: HighlightItem[]) => void;
}

export default function HighlightsPanel({
  t,
  timelinePath,
  videoPath,
  currentTime,
  onPickPhrase,
  onAddMarker,
  onChanged,
}: Props) {
  const [items, setItems] = useState<HighlightItem[]>([]);
  const [aiUsed, setAiUsed] = useState(false);
  const [busy, setBusy] = useState(false);
  const [stage, setStage] = useState<HighlightProgress | null>(null);
  const [error, setError] = useState<string | null>(null);
  const unlistenRef = useRef<(() => void) | null>(null);

  useEffect(() => {
    api
      .loadHighlights(videoPath)
      .then((h) => {
        setItems(h.items);
        setAiUsed(h.aiUsed);
      })
      .catch(() => {
        setItems([]);
        setAiUsed(false);
      });
  }, [videoPath]);

  useEffect(() => {
    let active = true;
    listen<HighlightProgress>("highlight-progress", (e) => {
      if (active) setStage(e.payload);
    }).then((fn) => {
      if (!active) fn();
      else unlistenRef.current = fn;
    });
    return () => {
      active = false;
      unlistenRef.current?.();
      unlistenRef.current = null;
    };
  }, []);

  const apply = (next: HighlightItem[], usedAi: boolean) => {
    setItems(next);
    setAiUsed(usedAi);
    onChanged(next);
  };

  const generate = async () => {
    setBusy(true);
    setError(null);
    setStage(null);
    try {
      const h = await api.highlightsGenerate(videoPath, timelinePath);
      apply(h.items, h.aiUsed);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
      setStage(null);
    }
  };

  return (
    <div className="panel">
      <h3>{t("highlights.title")}</h3>
      <div className="form-row">
        <button type="button" onClick={generate} disabled={busy}>
          {t("highlights.generate")}
        </button>
        {busy && (
          <button type="button" onClick={() => api.highlightsCancel()}>
            {t("highlights.cancel")}
          </button>
        )}
      </div>
      {busy && stage && <WorkProgress label={stageLabel(stage.stage, t)} value={stage.percent} />}
      {error && <div className="bad">{error}</div>}
      {!busy && items.length === 0 && <div className="dim">{t("highlights.empty")}</div>}
      {items.length > 0 && (
        <>
          <div className="dim">{aiUsed ? t("highlights.ai_used") : t("highlights.signal_only")}</div>
          <div className="transcript-list">
            {items.map((h, i) => (
              <div className="hl-row" key={`${h.start}-${i}`}>
                <button
                  type="button"
                  className="transcript-row"
                  data-current={(h.start <= currentTime && currentTime < h.end) || undefined}
                  onClick={() => onPickPhrase(h.start, h.end)}
                >
                  <span className="transcript-time">{fmtShort(h.start)}</span>
                  <span>{h.reason}</span>
                  <span className="dim">{Math.round(h.score * 100)}%</span>
                </button>
                <button
                  type="button"
                  title={t("highlights.marker")}
                  onClick={() => onAddMarker(h.start)}
                >
                  🚩
                </button>
                <button
                  type="button"
                  title={t("highlights.delete")}
                  onClick={() => {
                    if (!videoPath) return;
                    void api.highlightsDelete(videoPath, h.start).then(() => {
                      const next = items.filter((x) => x.start !== h.start);
                      setItems(next);
                      onChanged(next);
                    });
                  }}
                >
                  🗑
                </button>
              </div>
            ))}
          </div>
        </>
      )}
    </div>
  );
}

function stageLabel(stage: string, t: TFn): string {
  const key = `highlights.stage_${stage}`;
  const label = t(key);
  return label === key ? stage : label;
}
