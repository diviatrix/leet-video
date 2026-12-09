import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "./api";
import type { TFn } from "./i18n";
import { LANGUAGES } from "./languages";
import { fmtShort } from "./time";
import type { TranscriptFile } from "./types";

interface Stage {
  stage: string;
  done: number;
  total: number;
  percent: number;
}

interface Props {
  t: TFn;
  timelinePath: string;
  videoPath: string | null;
  defaultLanguage: string;
  onPickPhrase: (start: number, end: number) => void;
}

export default function TranscriptPanel({
  t,
  timelinePath,
  videoPath,
  defaultLanguage,
  onPickPhrase,
}: Props) {
  const [transcript, setTranscript] = useState<TranscriptFile | null>(null);
  const [query, setQuery] = useState("");
  const [language, setLanguage] = useState(defaultLanguage || "auto");
  const [busy, setBusy] = useState(false);
  const [stage, setStage] = useState<Stage | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api.loadTranscript(timelinePath).then(setTranscript).catch(() => setTranscript(null));
  }, [timelinePath]);

  useEffect(() => {
    const un = listen<Stage>("transcribe-progress", (e) => setStage(e.payload));
    return () => {
      void un.then((f) => f());
    };
  }, []);

  const run = () => {
    if (!videoPath) return;
    setBusy(true);
    setError(null);
    setStage({ stage: "load", done: 0, total: 1, percent: 0 });
    api
      .transcribe(videoPath, timelinePath, language)
      .then(() => api.loadTranscript(timelinePath))
      .then((file) => {
        setTranscript(file);
        setBusy(false);
        setStage(null);
      })
      .catch((e) => {
        setError(String(e));
        setBusy(false);
        setStage(null);
      });
  };

  const q = query.trim().toLowerCase();
  const segments = (transcript?.segments ?? []).filter((s) => !q || s.text.toLowerCase().includes(q));
  const stageLabel = stage
    ? t(`transcript.stage_${stage.stage}`) +
      (stage.stage === "transcribe" ? ` ${stage.done} / ${stage.total}` : "")
    : null;

  return (
    <div className="transcript">
      <h3>{t("transcript.title")}</h3>
      {videoPath ? (
        <>
          <div className="form-row">
            <button onClick={run} disabled={busy}>
              {t("transcript.transcribe")}
            </button>
            <label>
              {t("transcript.language")}
              <select value={language} onChange={(e) => setLanguage(e.target.value)}>
                {LANGUAGES.map((l) => (
                  <option key={l.code} value={l.code}>
                    {l.code === "auto" ? t("lang.auto") : l.label}
                  </option>
                ))}
              </select>
            </label>
          </div>
          {stage && (
            <div className="form-row">
              <span className="dim">{stageLabel}</span>
              <progress className="progress-bar" value={stage.percent} max={100} />
            </div>
          )}
        </>
      ) : (
        <div className="dim">{t("transcript.open_video")}</div>
      )}
      {error && <div className="bad">{error}</div>}
      {transcript && (
        <>
          <div className="form-row">
            <input
              value={query}
              placeholder={t("transcript.search")}
              onChange={(e) => setQuery(e.target.value)}
            />
          </div>
          <div className="transcript-list">
            {segments.map((s, i) => (
              <button
                type="button"
                key={`${s.start}-${i}`}
                className="transcript-row"
                onClick={() => onPickPhrase(s.start, s.end)}
              >
                <span className="transcript-time">{fmtShort(s.start)}</span>
                <span>{s.text}</span>
              </button>
            ))}
          </div>
        </>
      )}
    </div>
  );
}
