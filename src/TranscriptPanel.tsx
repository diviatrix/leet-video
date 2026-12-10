import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "./api";
import type { TFn } from "./i18n";
import { LANGUAGES } from "./languages";
import WorkProgress from "./WorkProgress";
import { fmtShort } from "./time";
import type { SttModelStatus, TranscriptFile } from "./types";

interface Stage {
  stage: string;
  done: number;
  total: number;
  percent: number;
  part_secs: number;
}

interface Props {
  t: TFn;
  timelinePath: string;
  videoPath: string | null;
  defaultLanguage: string;
  sttEngine: string;
  defaultModel: string;
  onModelChange: (id: string) => void;
  onPickPhrase: (start: number, end: number) => void;
}

export default function TranscriptPanel({
  t,
  timelinePath,
  videoPath,
  defaultLanguage,
  sttEngine,
  defaultModel,
  onModelChange,
  onPickPhrase,
}: Props) {
  const [transcript, setTranscript] = useState<TranscriptFile | null>(null);
  const [query, setQuery] = useState("");
  const [language, setLanguage] = useState(defaultLanguage || "auto");
  const [busy, setBusy] = useState(false);
  const [stage, setStage] = useState<Stage | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [models, setModels] = useState<SttModelStatus[]>([]);

  useEffect(() => {
    api.loadTranscript(timelinePath).then(setTranscript).catch(() => setTranscript(null));
    setStage(null);
    setBusy(false);
  }, [timelinePath]);

  useEffect(() => {
    api.sttModels().then(setModels).catch(() => setModels([]));
  }, []);

  useEffect(() => {
    const un = listen<Stage>("transcribe-progress", (e) => {
      setStage(e.payload);
      if (e.payload.stage === "transcribe" && e.payload.done > 0) {
        api.loadTranscript(timelinePath).then(setTranscript).catch(() => {});
      }
    });
    return () => {
      void un.then((f) => f());
    };
  }, [timelinePath]);

  const run = (resume: boolean) => {
    if (!videoPath) return;
    setBusy(true);
    setError(null);
    setStage({ stage: "load", done: 0, total: 1, percent: 0, part_secs: 0 });
    api
      .transcribe(videoPath, timelinePath, language, resume)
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

  const installed = models.filter((m) => m.downloaded);
  const partial = !!transcript && !transcript.finished && transcript.transcribed_secs > 0;

  const q = query.trim().toLowerCase();
  const segments = (transcript?.segments ?? []).filter((s) => !q || s.text.toLowerCase().includes(q));
  const stageLabel = stage
    ? (stage.stage === "transcribe" || stage.stage === "stopped"
        ? `${t(`transcript.stage_${stage.stage}`)} ${stage.done} / ${stage.total}`
        : t(`transcript.stage_${stage.stage}`)) +
      (stage.stage === "transcribe"
        ? ` · ${stage.part_secs >= 60 ? stage.part_secs / 60 : stage.part_secs} ${
            stage.part_secs >= 60 ? t("transcript.parts_unit") : t("transcript.unit_s")
          }`
        : "")
    : null;

  return (
    <div className="transcript">
      <h3>{t("transcript.title")}</h3>
      {videoPath ? (
        <>
          <div className="form-row">
            {busy ? (
              <button onClick={() => void api.transcribeCancel()}>{t("transcript.stop")}</button>
            ) : partial ? (
              <>
                <button onClick={() => run(false)}>{t("transcript.start")}</button>
                <button onClick={() => run(true)}>{t("transcript.proceed")}</button>
              </>
            ) : (
              <button onClick={() => run(false)}>{t("transcript.transcribe")}</button>
            )}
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
            {sttEngine === "local" &&
              (installed.length > 0 ? (
                <label>
                  {t("transcript.model")}
                  <select value={defaultModel} onChange={(e) => onModelChange(e.target.value)}>
                    {installed.map((m) => (
                      <option key={m.id} value={m.id}>
                        {m.name}
                      </option>
                    ))}
                  </select>
                </label>
              ) : (
                <span className="dim">{t("transcript.no_models")}</span>
              ))}
          </div>
          {stage && <WorkProgress label={stageLabel ?? ""} value={stage.percent} />}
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
