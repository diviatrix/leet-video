import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "./api";
import type { TFn } from "./i18n";
import { LANGUAGES } from "./languages";
import WorkProgress from "./WorkProgress";
import { fmtShort } from "./time";
import type { SttModelStatus, TranscriptFile, TranscriptSegment } from "./types";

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
  currentTime: number;
  defaultLanguage: string;
  sttEngine: string;
  defaultModel: string;
  onModelChange: (id: string) => void;
  onPickPhrase: (start: number, end: number) => void;
  onSegmentsChange: (segments: TranscriptSegment[]) => void;
  onAddPhrases: (phrases: TranscriptSegment[]) => void;
  onDeletePhraseCrops: (phrases: TranscriptSegment[]) => void;
}

export default function TranscriptPanel({
  t,
  timelinePath,
  videoPath,
  currentTime,
  defaultLanguage,
  sttEngine,
  defaultModel,
  onModelChange,
  onPickPhrase,
  onSegmentsChange,
  onAddPhrases,
  onDeletePhraseCrops,
}: Props) {
  const [transcript, setTranscript] = useState<TranscriptFile | null>(null);
  const [query, setQuery] = useState("");
  const [language, setLanguage] = useState(defaultLanguage || "auto");
  const [busy, setBusy] = useState(false);
  const [stopping, setStopping] = useState(false);
  const [stage, setStage] = useState<Stage | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [models, setModels] = useState<SttModelStatus[]>([]);
  const [selected, setSelected] = useState<Set<number>>(new Set());
  const [editing, setEditing] = useState<number | null>(null);
  const [editText, setEditText] = useState("");
  const editActionRef = useRef<"save" | "cancel" | null>(null);
  const [confirmDelete, setConfirmDelete] = useState(false);

  const reload = () => {
    api.loadTranscript(timelinePath).then(setTranscript).catch(() => setTranscript(null));
  };

  useEffect(() => {
    onSegmentsChange(transcript?.segments ?? []);
  }, [transcript, onSegmentsChange]);

  useEffect(() => {
    reload();
    setStage(null);
    setBusy(false);
    setStopping(false);
    setSelected(new Set());
    setEditing(null);
    setConfirmDelete(false);
  }, [timelinePath]);

  useEffect(() => {
    api.sttModels().then(setModels).catch(() => setModels([]));
  }, []);

  useEffect(() => {
    const un = listen<Stage>("transcribe-progress", (e) => {
      setStage(e.payload);
      if (e.payload.stage === "transcribe" && e.payload.done > 0) {
        reload();
      }
    });
    return () => {
      void un.then((f) => f());
    };
  }, [timelinePath]);

  const run = (resume: boolean) => {
    if (!videoPath) return;
    setBusy(true);
    setStopping(false);
    setError(null);
    setStage({ stage: "load", done: 0, total: 1, percent: 0 });
    api
      .transcribe(videoPath, timelinePath, language, resume)
      .then(() => api.loadTranscript(timelinePath))
      .then((file) => {
        setTranscript(file);
        setBusy(false);
        setStopping(false);
        setStage(null);
      })
      .catch((e) => {
        setError(String(e));
        setBusy(false);
        setStopping(false);
        setStage(null);
      });
  };

  const stop = () => {
    setStopping(true);
    api.transcribeCancel().catch(() => setStopping(false));
  };

  const toggle = (start: number) => {
    setSelected((cur) => {
      const next = new Set(cur);
      if (next.has(start)) {
        next.delete(start);
      } else {
        next.add(start);
      }
      return next;
    });
  };

  const startEdit = (start: number, text: string) => {
    editActionRef.current = null;
    setEditing(start);
    setEditText(text);
  };

  const finishEdit = (save: boolean) => {
    if (editing === null) return;
    const start = editing;
    const text = editText;
    editActionRef.current = save ? "save" : "cancel";
    setEditing(null);
    if (!save) return;
    api.transcriptEdit(timelinePath, start, text).then(reload).catch((e) => setError(String(e)));
  };

  const onEditBlur = () => {
    const action = editActionRef.current;
    editActionRef.current = null;
    if (action) return;
    finishEdit(true);
  };

  const deleteSegment = (start: number) => {
    api
      .transcriptDeleteSegment(timelinePath, start)
      .then(reload)
      .catch((e) => setError(String(e)));
    setSelected((cur) => {
      const next = new Set(cur);
      next.delete(start);
      return next;
    });
  };

  const deleteTranscript = () => {
    api
      .transcriptDelete(timelinePath)
      .then(() => {
        setTranscript(null);
        setSelected(new Set());
        setConfirmDelete(false);
      })
      .catch((e) => setError(String(e)));
  };

  const installed = models.filter((m) => m.downloaded);
  const partial = !!transcript && !transcript.finished && transcript.transcribed_secs > 0;
  const selectedSegs = (transcript?.segments ?? []).filter((s) => selected.has(s.start));

  const q = query.trim().toLowerCase();
  const segments = (transcript?.segments ?? []).filter((s) => !q || s.text.toLowerCase().includes(q));
  const stageLabel = stage
    ? stage.stage === "transcribe" || stage.stage === "stopped"
      ? `${t(`transcript.stage_${stage.stage}`)} ${stage.done} / ${stage.total}`
      : t(`transcript.stage_${stage.stage}`)
    : null;

  return (
    <div className="transcript">
      <h3>{t("transcript.title")}</h3>
      {videoPath ? (
        <>
          <div className="form-row">
            {busy ? (
              <button type="button" disabled={stopping} onClick={stop}>
                {stopping ? t("transcript.stopping") : t("transcript.stop")}
              </button>
            ) : partial ? (
              <>
                <button type="button" onClick={() => run(false)}>
                  {t("transcript.start")}
                </button>
                <button type="button" onClick={() => run(true)}>
                  {t("transcript.proceed")}
                </button>
              </>
            ) : (
              <button type="button" onClick={() => run(false)}>
                {t("transcript.transcribe")}
              </button>
            )}
            <label className="inline-field">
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
                <label className="inline-field">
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
            {confirmDelete ? (
              <button type="button" className="bad" onClick={deleteTranscript}>
                {t("transcript.delete_confirm")}
              </button>
            ) : (
              <button type="button" onClick={() => setConfirmDelete(true)}>
                {t("transcript.delete_transcript")}
              </button>
            )}
          </div>
          {selected.size > 0 && (
            <div className="form-row">
              <span className="dim">{t("transcript.selected", selected.size)}</span>
              <button
                type="button"
                onClick={() => {
                  onAddPhrases(selectedSegs);
                  setSelected(new Set());
                }}
              >
                {t("transcript.add_clips")}
              </button>
              <button
                type="button"
                onClick={() => {
                  onDeletePhraseCrops(selectedSegs);
                  setSelected(new Set());
                }}
              >
                {t("transcript.delete_crop")}
              </button>
            </div>
          )}
          <div className="transcript-list">
            {segments.map((s, i) => (
              <div
                key={`${s.start}-${i}`}
                className="transcript-row"
                data-selected={selected.has(s.start) || undefined}
                data-current={(s.start <= currentTime && currentTime < s.end) || undefined}
              >
                <input
                  type="checkbox"
                  checked={selected.has(s.start)}
                  onChange={() => toggle(s.start)}
                />
                <button
                  type="button"
                  className="transcript-time"
                  onClick={() => onPickPhrase(s.start, s.end)}
                >
                  {fmtShort(s.start)}
                </button>
                {editing === s.start ? (
                  <input
                    className="transcript-text"
                    data-editing=""
                    value={editText}
                    autoFocus
                    onChange={(e) => setEditText(e.target.value)}
                    onBlur={onEditBlur}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") finishEdit(true);
                      if (e.key === "Escape") finishEdit(false);
                    }}
                  />
                ) : (
                  <button
                    type="button"
                    className="transcript-text"
                    onClick={() => onPickPhrase(s.start, s.end)}
                  >
                    {s.text}
                  </button>
                )}
                <span className="transcript-tools">
                  <button
                    type="button"
                    title={t("transcript.edit")}
                    onClick={() => startEdit(s.start, s.text)}
                  >
                    ✎
                  </button>
                  <button
                    type="button"
                    title={t("transcript.delete")}
                    onClick={() => deleteSegment(s.start)}
                  >
                    ✕
                  </button>
                </span>
              </div>
            ))}
          </div>
        </>
      )}
    </div>
  );
}
