import { useEffect, useMemo, useState } from "react";
import {
  Button,
  CheckboxField,
  EmptyState,
  Field,
  ItemRow,
  Section,
  SliderField,
  TextField,
  TextInput,
} from "./ui/kit";
import { api } from "./api";
import { reportError } from "./errors";
import type { TFn } from "./i18n";
import { selectionTarget, type Selection } from "./selection";
import { fmtHms, parseHms, basename } from "./time";
import type {
  Clip,
  ClipPatch,
  ImportKind,
  Track,
  V2Clip,
  V2Timeline,
} from "./types";
import { findClip, linkedDataImports, type OpenProject } from "./useProject";

interface Props {
  t: TFn;
  selection: Selection;
  projectName: string;
  counts: { tracks: number; clips: number; markers: number; imports: number };
  clips: Clip[];
  tracks: Track[];
  timeline: V2Timeline | null;
  project: OpenProject | null;
  onPatchClip: (clipId: string, patch: ClipPatch) => void;
  onSetWindow: (clipId: string, start: number, inT: number, outT: number) => void;
  onCropClip: (clipId: string) => void;
}

const entries = (data: unknown, key: string): number => {
  const value = (data as Record<string, unknown> | null | undefined)?.[key];
  return Array.isArray(value) ? value.length : 0;
};

const dataSummary = (t: TFn, kind: ImportKind, data: unknown): string => {
  if (kind === "tracking") return t("inspector.data_markers", entries(data, "markers"));
  if (kind === "transcript") return t("inspector.data_segments", entries(data, "segments"));
  return t("inspector.data_items", entries(data, "items"));
};

export default function Inspector({
  t,
  selection,
  projectName,
  counts,
  clips,
  tracks,
  timeline,
  project,
  onPatchClip,
  onSetWindow,
  onCropClip,
}: Props) {
  const target = selectionTarget(selection);
  const v2clip = useMemo(
    () => findClip(timeline, selection.clipIds[0] ?? null),
    [timeline, selection.clipIds],
  );
  const v1clip = useMemo(
    () => clips.find((c) => c.id === selection.clipIds[0]) ?? null,
    [clips, selection.clipIds],
  );
  const clip = v2clip ?? v1clip;
  const track = useMemo(() => {
    const id = selection.trackIds[0];
    return (
      (timeline?.tracks ?? []).find((tr) => tr.id === id) ??
      tracks.find((tr) => tr.id === id) ??
      null
    );
  }, [timeline, tracks, selection.trackIds]);
  const mediaId = clip?.import ?? null;
  const linked = useMemo(
    () => (project && mediaId ? linkedDataImports(project.file.imports, mediaId) : []),
    [project, mediaId],
  );
  const [dataFiles, setDataFiles] = useState<Record<string, unknown>>({});
  useEffect(() => {
    setDataFiles({});
    if (!project) return;
    for (const item of linked) {
      void api
        .loadImportData(project.dir, item.id)
        .then((data) => setDataFiles((cur) => ({ ...cur, [item.id]: data })))
        .catch(reportError);
    }
  }, [linked, project]);
  const targetLabel =
    target === "timeline"
      ? t("inspector.target_timeline")
      : target === "clips"
        ? t("inspector.target_clips", selection.clipIds.length)
        : t("inspector.target_tracks", selection.trackIds.length);
  const originName = (id: string | null | undefined): string => {
    const record = project?.file.imports.find((i) => i.id === id);
    return record ? basename(record.origin) : "";
  };
  const displayName = v2clip
    ? (v2clip.name ?? originName(v2clip.import))
    : (v1clip?.name ?? "");
  const inT = (v2clip?.in ?? v1clip?.in ?? 0) as number;
  const outT = (v2clip?.out ?? v1clip?.out ?? 0) as number;
  const volume = v2clip ? (v2clip.volume ?? 1) : (v1clip?.audio.volume ?? 1);
  const text = clip?.text ?? "";
  const windowLive = !!v2clip && v2clip.kind !== "text" && v2clip.in != null && v2clip.out != null;
  const commitWindow = (which: "in" | "out", raw: string) => {
    const c = v2clip;
    if (!c || c.in == null || c.out == null) return;
    const parsed = parseHms(raw);
    if (parsed === null) return;
    if (which === "in" && parsed < c.out) onSetWindow(c.id, c.start, parsed, c.out);
    if (which === "out" && parsed > c.in) onSetWindow(c.id, c.start, c.in, parsed);
  };
  const timeField = (c: V2Clip | Clip | null, which: "in" | "out") => {
    const value = which === "in" ? inT : outT;
    const id = c?.id ?? "none";
    return (
      <TextInput
        key={`${id}-${which}-${value}`}
        defaultValue={fmtHms(value)}
        disabled={!windowLive}
        onBlur={(e) => commitWindow(which, e.target.value)}
      />
    );
  };
  return (
    <div className="inspector">
      <div className="inspector-head">
        <span>{t("inspector.title")}</span>
        <span className="dim">{targetLabel}</span>
      </div>
      {target === "timeline" && (
        <Section title={t("inspector.timeline")}>
          <TextField label={t("inspector.name")} value={projectName} disabled />
          <span className="dim">
            {t(
              "inspector.counts",
              counts.tracks,
              counts.clips,
              counts.markers,
              counts.imports,
            )}
          </span>
        </Section>
      )}
      {track && (
        <Section title={t("inspector.track")}>
          <TextField label={t("inspector.name")} value={track.name} disabled />
          <CheckboxField label={t("inspector.mute")} checked={track.muted} disabled />
        </Section>
      )}
      <Section title={t("inspector.clip")}>
        {!clip && <EmptyState>{t("inspector.select_clip")}</EmptyState>}
        {v2clip ? (
          <Field label={t("inspector.name")}>
            <TextInput
              key={`${v2clip.id}-name-${v2clip.name ?? ""}`}
              defaultValue={displayName}
              onBlur={(e) =>
                onPatchClip(v2clip.id, { name: e.target.value.trim() || null })
              }
            />
          </Field>
        ) : (
          <TextField label={t("inspector.name")} value={displayName} disabled />
        )}
        <div className="row">
          <Field label={t("inspector.in")}>{timeField(clip, "in")}</Field>
          <Field label={t("inspector.out")}>{timeField(clip, "out")}</Field>
        </div>
        <SliderField
          label={t("inspector.volume")}
          value={volume}
          min={0}
          max={2}
          step={0.05}
          disabled={!v2clip || v2clip.kind === "text"}
          onChange={(v) => v2clip && onPatchClip(v2clip.id, { volume: v })}
        />
        <div className="row">
          <Button
            disabled={!v2clip || (v2clip.kind !== "video" && v2clip.kind !== "image")}
            onClick={() => v2clip && onCropClip(v2clip.id)}
          >
            {t("timeline.crop")}
          </Button>
          <Button
            disabled={!v2clip || !v2clip.crop}
            onClick={() => v2clip && onPatchClip(v2clip.id, { crop: null })}
          >
            {t("timeline.crop_reset")}
          </Button>
        </div>
        <TextField label={t("inspector.text")} value={text} disabled />
        <Section title={t("inspector.data")}>
          {!clip || !mediaId ? (
            <EmptyState>{t("inspector.data_unlinked")}</EmptyState>
          ) : linked.length === 0 ? (
            <EmptyState>{t("inspector.data_empty")}</EmptyState>
          ) : (
            linked.map((item) => (
              <ItemRow key={item.id}>
                <span className="kind-label">{t(`project.kind_${item.kind}`)}</span>
                <span className="dim">{item.id}</span>
                <span className="dim">{dataSummary(t, item.kind, dataFiles[item.id])}</span>
              </ItemRow>
            ))
          )}
        </Section>
      </Section>
    </div>
  );
}
