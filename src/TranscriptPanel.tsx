import { useEffect, useMemo, useRef, useState } from "react";
import { Button, CheckboxField, EmptyState, Field, Row, Select, TextInput } from "./ui/kit";
import Modal from "./ui/Modal";
import { expectArray, reportError } from "./errors";
import { useTauriEvent } from "./useTauriEvent";
import { api } from "./api";
import type { TFn } from "./i18n";
import { LANGUAGES } from "./languages";
import WorkProgress from "./WorkProgress";
import { basename, fmtShort } from "./time";
import type {
  ImportRecord,
  SttModelStatus,
  SubsGenerateDto,
  SubsMode,
  TranscriptFile,
  TranscriptSegment,
  V2Timeline,
} from "./types";
import { findClip, type OpenProject } from "./useProject";
import type { Selection } from "./selection";

interface Stage {
  stage: string;
  done: number;
  total: number;
  percent: number;
}

interface Target {
  media: ImportRecord;
  transcript: ImportRecord | null;
}

interface Props {
  t: TFn;
  project: OpenProject | null;
  timeline: V2Timeline | null;
  selection: Selection;
  currentTime: number;
  defaultLanguage: string;
  sttEngine: string;
  defaultModel: string;
  onModelChange: (id: string) => void;
  onPickPhrase: (start: number, end: number) => void;
  onSegmentsChange: (segments: TranscriptSegment[]) => void;
  onTranscribe: (mediaId: string, language: string, resume: boolean) => Promise<void>;
  onPatchPhrase: (dataId: string, segmentId: number, text: string) => Promise<TranscriptFile>;
  onDeletePhrase: (
    dataId: string,
    segmentId: number,
    cutVideo: boolean,
  ) => Promise<{ transcript: TranscriptFile }>;
  onGenerateSubs: (clipIds: string[], mode: SubsMode | null) => Promise<SubsGenerateDto>;
}

export default function TranscriptPanel({
  t,
  project,
  timeline,
  selection,
  currentTime,
  defaultLanguage,
  sttEngine,
  defaultModel,
  onModelChange,
  onPickPhrase,
  onSegmentsChange,
  onTranscribe,
  onPatchPhrase,
  onDeletePhrase,
  onGenerateSubs,
}: Props) {
  const [files, setFiles] = useState<Record<string, TranscriptFile | null>>({});
  const [reloadNonce, setReloadNonce] = useState(0);
  const [query, setQuery] = useState("");
  const [language, setLanguage] = useState(defaultLanguage || "auto");
  const [busy, setBusy] = useState<string | null>(null);
  const [stopping, setStopping] = useState(false);
  const [stage, setStage] = useState<Stage | null>(null);
  const [models, setModels] = useState<SttModelStatus[]>([]);
  const [cutVideo, setCutVideo] = useState(false);
  const [editing, setEditing] = useState<{ dataId: string; segmentId: number } | null>(null);
  const [editText, setEditText] = useState("");
  const editActionRef = useRef<"save" | "cancel" | null>(null);
  const [confirmRerun, setConfirmRerun] = useState<string | null>(null);
  const [subsAsk, setSubsAsk] = useState<{ clipIds: string[]; names: string[] } | null>(null);

  const targets = useMemo<Target[]>(() => {
    const imports = project?.file.imports ?? [];
    const selected = selection.clipIds
      .map((id) => findClip(timeline, id)?.import)
      .filter((id): id is string => !!id);
    const ids =
      selected.length > 0
        ? [...new Set(selected)]
        : imports
            .filter((i) => i.kind === "video" || i.kind === "audio" || i.kind === "image")
            .map((i) => i.id);
    return ids
      .map((id) => {
        const media = imports.find((i) => i.id === id) ?? null;
        if (!media) return null;
        const transcript = imports.find((i) => i.parent === id && i.kind === "transcript") ?? null;
        return { media, transcript };
      })
      .filter((target): target is Target => target !== null);
  }, [project, timeline, selection]);

  useEffect(() => {
    if (!project) {
      setFiles({});
      return;
    }
    let alive = true;
    const load = async () => {
      const next: Record<string, TranscriptFile | null> = {};
      for (const target of targets) {
        if (!target.transcript) continue;
        next[target.transcript.id] = (await api.loadImportData(
          project.dir,
          target.transcript.id,
        )) as TranscriptFile;
      }
      if (alive) setFiles(next);
    };
    void load().catch(reportError);
    return () => {
      alive = false;
    };
  }, [project, targets, reloadNonce]);

  useEffect(() => {
    onSegmentsChange(Object.values(files).flatMap((file) => file?.segments ?? []));
  }, [files, onSegmentsChange]);

  useEffect(() => {
    api.sttModels().then((v) => setModels(expectArray(v))).catch(reportError);
  }, []);

  useTauriEvent<Stage>("transcribe-progress", (payload) => {
    setStage(payload);
    if (payload.stage === "transcribe" && payload.done > 0) {
      setReloadNonce((n) => n + 1);
    }
  });

  const run = (mediaId: string, resume: boolean) => {
    setBusy(mediaId);
    setConfirmRerun(null);
    setStopping(false);
    setStage({ stage: "load", done: 0, total: 1, percent: 0 });
    onTranscribe(mediaId, language, resume)
      .then(() => setReloadNonce((n) => n + 1))
      .catch(reportError)
      .finally(() => {
        setBusy(null);
        setStage(null);
      });
  };

  const requestRun = (target: Target, resume: boolean) => {
    if (!resume && target.transcript && confirmRerun !== target.media.id) {
      setConfirmRerun(target.media.id);
      return;
    }
    run(target.media.id, resume);
  };

  const stop = () => {
    setStopping(true);
    api.transcribeCancel().then(() => setStopping(false)).catch(reportError);
  };

  const startEdit = (dataId: string, segmentId: number, text: string) => {
    editActionRef.current = null;
    setEditing({ dataId, segmentId });
    setEditText(text);
  };

  const finishEdit = (save: boolean) => {
    if (!editing) return;
    const { dataId, segmentId } = editing;
    const text = editText;
    editActionRef.current = save ? "save" : "cancel";
    setEditing(null);
    if (!save) return;
    onPatchPhrase(dataId, segmentId, text)
      .then((file) => setFiles((cur) => ({ ...cur, [dataId]: file })))
      .catch(reportError);
  };

  const onEditBlur = () => {
    const action = editActionRef.current;
    editActionRef.current = null;
    if (action) return;
    finishEdit(true);
  };

  const deletePhrase = (dataId: string, segmentId: number) => {
    onDeletePhrase(dataId, segmentId, cutVideo)
      .then((dto) => setFiles((cur) => ({ ...cur, [dataId]: dto.transcript })))
      .catch(reportError);
  };

  const requestSubs = () => {
    const clipIds = selection.clipIds;
    onGenerateSubs(clipIds, null)
      .then((dto) => {
        if (dto.conflicts.length > 0) setSubsAsk({ clipIds, names: dto.conflicts });
      })
      .catch(reportError);
  };

  const chooseSubs = (mode: SubsMode) => {
    const ask = subsAsk;
    setSubsAsk(null);
    if (!ask) return;
    onGenerateSubs(ask.clipIds, mode).catch(reportError);
  };

  const installed = models.filter((m) => m.downloaded);
  const q = query.trim().toLowerCase();
  const stageLabel = stage
    ? stage.stage === "transcribe" || stage.stage === "stopped"
      ? `${t(`transcript.stage_${stage.stage}`)} ${stage.done} / ${stage.total}`
      : t(`transcript.stage_${stage.stage}`)
    : null;
  const subsTargetLabel =
    selection.clipIds.length > 0
      ? t("transcript.subs_target_clips", selection.clipIds.length)
      : t("transcript.subs_target_all");

  return (
    <div className="transcript">
      <h3>{t("transcript.title")}</h3>
      {!project ? (
        <EmptyState>{t("transcript.open_project")}</EmptyState>
      ) : (
        <>
          <Row>
            <Field variant="inline">
              {t("transcript.language")}
              <Select value={language} onChange={(e) => setLanguage(e.target.value)}>
                {LANGUAGES.map((l) => (
                  <option key={l.code} value={l.code}>
                    {l.code === "auto" ? t("lang.auto") : l.label}
                  </option>
                ))}
              </Select>
            </Field>
            {sttEngine === "local" &&
              (installed.length > 0 ? (
                <Field variant="inline">
                  {t("transcript.model")}
                  <Select value={defaultModel} onChange={(e) => onModelChange(e.target.value)}>
                    {installed.map((m) => (
                      <option key={m.id} value={m.id}>
                        {m.name}
                      </option>
                    ))}
                  </Select>
                </Field>
              ) : (
                <span className="dim">{t("transcript.no_models")}</span>
              ))}
          </Row>
          <Row>
            <CheckboxField
              label={t("transcript.cut_video")}
              checked={cutVideo}
              onChange={setCutVideo}
            />
          </Row>
          <Row>
            <TextInput
              value={query}
              placeholder={t("transcript.search")}
              onChange={(e) => setQuery(e.target.value)}
            />
            <Button onClick={requestSubs}>{t("transcript.generate_subs")}</Button>
            <span className="dim">{subsTargetLabel}</span>
          </Row>
          {stage && <WorkProgress label={stageLabel ?? ""} value={stage.percent} />}
          {targets.length === 0 && <EmptyState>{t("transcript.no_media")}</EmptyState>}
          {targets.map((target) => {
            const dataId = target.transcript?.id ?? "";
            const file = target.transcript ? files[target.transcript.id] : null;
            const partial = !!file && !file.finished && file.transcribed_secs > 0;
            const segments = (file?.segments ?? []).filter(
              (s) => !q || s.text.toLowerCase().includes(q),
            );
            return (
              <div className="transcript-media" key={target.media.id}>
                <Row>
                  <span className="transcript-media-name">{basename(target.media.origin)}</span>
                  {busy === target.media.id ? (
                    <Button disabled={stopping} onClick={stop}>
                      {stopping ? t("transcript.stopping") : t("transcript.stop")}
                    </Button>
                  ) : partial ? (
                    <>
                      <Button
                        className={confirmRerun === target.media.id ? "bad" : undefined}
                        onClick={() => requestRun(target, false)}
                      >
                        {confirmRerun === target.media.id
                          ? t("transcript.rerun_confirm")
                          : t("transcript.start")}
                      </Button>
                      <Button onClick={() => requestRun(target, true)}>
                        {t("transcript.proceed")}
                      </Button>
                    </>
                  ) : (
                    <Button
                      className={confirmRerun === target.media.id ? "bad" : undefined}
                      onClick={() => requestRun(target, false)}
                    >
                      {confirmRerun === target.media.id
                        ? t("transcript.rerun_confirm")
                        : t("transcript.transcribe")}
                    </Button>
                  )}
                </Row>
                {!file ? (
                  <div className="dim">{t("transcript.no_transcript")}</div>
                ) : (
                  <div className="transcript-list">
                    {segments.map((s, i) => (
                      <div
                        key={`${s.start}-${i}`}
                        className="transcript-row"
                        data-current={
                          s.start <= currentTime && currentTime < s.end ? "" : undefined
                        }
                      >
                        <Button
                          className="transcript-time"
                          onClick={() => onPickPhrase(s.start, s.end)}
                        >
                          {fmtShort(s.start)}
                        </Button>
                        {editing?.dataId === dataId && editing.segmentId === s.start ? (
                          <TextInput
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
                          <Button
                            className="transcript-text"
                            onClick={() => onPickPhrase(s.start, s.end)}
                          >
                            {s.text}
                          </Button>
                        )}
                        <span className="transcript-tools">
                          <Button
                            title={t("transcript.edit")}
                            onClick={() => startEdit(dataId, s.start, s.text)}
                          >
                            ✎
                          </Button>
                          <Button
                            title={t("transcript.delete")}
                            onClick={() => deletePhrase(dataId, s.start)}
                          >
                            ✕
                          </Button>
                        </span>
                      </div>
                    ))}
                  </div>
                )}
              </div>
            );
          })}
        </>
      )}
      {subsAsk && (
        <Modal title={t("transcript.subs_conflict_title")} onClose={() => setSubsAsk(null)}>
          <div>{t("transcript.subs_conflict", subsAsk.names.join(", "))}</div>
          <Row>
            <Button onClick={() => chooseSubs("replace")}>{t("transcript.subs_replace")}</Button>
            <Button onClick={() => chooseSubs("append")}>{t("transcript.subs_append")}</Button>
            <Button onClick={() => setSubsAsk(null)}>{t("transcript.cancel")}</Button>
          </Row>
        </Modal>
      )}
    </div>
  );
}
