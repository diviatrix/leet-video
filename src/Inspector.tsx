import { useEffect, useMemo, useState } from "react";
import {
  CheckboxField,
  EmptyState,
  ItemRow,
  NumberField,
  Section,
  SliderField,
  TextField,
} from "./ui/kit";
import { api } from "./api";
import { reportError } from "./errors";
import type { TFn } from "./i18n";
import { selectionTarget, type Selection } from "./selection";
import type { Clip, ImportKind, ImportRecord, Track } from "./types";
import type { OpenProject } from "./useProject";

interface Props {
  t: TFn;
  selection: Selection;
  projectName: string;
  counts: { tracks: number; clips: number; markers: number; imports: number };
  clips: Clip[];
  tracks: Track[];
  project: OpenProject | null;
}

const DATA_KINDS: ImportKind[] = ["tracking", "transcript", "highlights"];

const linkedData = (imports: ImportRecord[], mediaId: string): ImportRecord[] =>
  imports.filter((i) => i.parent === mediaId && DATA_KINDS.includes(i.kind));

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
  project,
}: Props) {
  const target = selectionTarget(selection);
  const clip = useMemo(
    () => clips.find((c) => c.id === selection.clipIds[0]) ?? null,
    [clips, selection.clipIds],
  );
  const track = useMemo(
    () => tracks.find((tr) => tr.id === selection.trackIds[0]) ?? null,
    [tracks, selection.trackIds],
  );
  const mediaId = clip?.import ?? null;
  const linked = useMemo(
    () => (project && mediaId ? linkedData(project.file.imports, mediaId) : []),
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
  return (
    <div className="inspector">
      <div className="inspector-head">
        <span>{t("inspector.title")}</span>
        <span className="dim">{targetLabel}</span>
      </div>
      {target === "timeline" && (
        <Section title={t("inspector.timeline")}>
          <TextField label={t("inspector.name")} value={projectName} disabled onChange={() => {}} />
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
          <TextField label={t("inspector.name")} value={track.name} disabled onChange={() => {}} />
          <CheckboxField
            label={t("inspector.mute")}
            checked={track.muted}
            disabled
            onChange={() => {}}
          />
        </Section>
      )}
      <Section title={t("inspector.clip")}>
        {!clip && <EmptyState>{t("inspector.select_clip")}</EmptyState>}
        <TextField label={t("inspector.name")} value={clip?.name ?? ""} disabled onChange={() => {}} />
        <div className="row">
          <NumberField label={t("inspector.in")} value={clip?.in ?? 0} disabled onChange={() => {}} />
          <NumberField label={t("inspector.out")} value={clip?.out ?? 0} disabled onChange={() => {}} />
        </div>
        <SliderField
          label={t("inspector.volume")}
          value={clip?.audio.volume ?? 1}
          min={0}
          max={1}
          step={0.05}
          disabled
          onChange={() => {}}
        />
        <TextField
          label={t("inspector.text")}
          value={clip?.text ?? ""}
          disabled
          onChange={() => {}}
        />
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
