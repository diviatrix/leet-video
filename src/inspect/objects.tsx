import { useEffect, useMemo, useState } from "react";
import { api } from "../api";
import { reportError } from "../errors";
import type { TFn } from "../i18n";
import { basename, fmtShort } from "../time";
import type {
  Clip,
  ClipPatch,
  FlagDef,
  ImportRecord,
  Marker,
  Track,
  V2Clip,
  V2Track,
  WatermarkConfig,
} from "../types";
import { linkedDataImports, type OpenProject } from "../useProject";
import { EmptyState, ItemRow, Section } from "../ui/kit";
import type { Field } from "./fields";

export interface Inspectable {
  readonly key: string;
  readonly title: string;
  readonly subtitle?: string;
  fields(): Field[];
}

export interface TimelineData {
  t: TFn;
  name: string;
  counts: { tracks: number; clips: number; markers: number; imports: number };
  watermark: WatermarkConfig | null;
}

export interface ClipData {
  t: TFn;
  v2: V2Clip | null;
  v1: Clip | null;
  project: OpenProject | null;
}

export interface TrackData {
  t: TFn;
  track: V2Track | Track | null;
}

export interface WatermarkData {
  t: TFn;
  value: WatermarkConfig | null;
}

export interface ImportData {
  t: TFn;
  record: ImportRecord | null;
  project: OpenProject | null;
}

export interface MarkerData {
  t: TFn;
  marker: Marker | null;
  flags: FlagDef[];
}

export interface QueueClipData {
  t: TFn;
  clips: Clip[];
}

export interface WatermarkIntents {
  onChange: (patch: Partial<WatermarkConfig>) => void;
}

export interface TimelineIntents extends WatermarkIntents {
  onEdit: () => void;
}

export interface ClipIntents {
  patch: (clipId: string, patch: ClipPatch) => void;
  setWindow: (clipId: string, start: number, inT: number, outT: number) => void;
  crop: (clipId: string) => void;
}

export interface QueueIntents {
  onChange: (clips: Clip[]) => void;
}

const entries = (data: unknown, key: string): number => {
  const value = (data as Record<string, unknown> | null | undefined)?.[key];
  return Array.isArray(value) ? value.length : 0;
};

const dataSummary = (t: TFn, kind: ImportRecord["kind"], data: unknown): string => {
  if (kind === "tracking") return t("inspector.data_markers", entries(data, "markers"));
  if (kind === "transcript") return t("inspector.data_segments", entries(data, "segments"));
  return t("inspector.data_items", entries(data, "items"));
};

const originName = (project: OpenProject | null, id: string | null | undefined): string => {
  const record = project?.file.imports.find((i) => i.id === id);
  return record ? basename(record.origin) : "";
};

const windowOk = (which: "in" | "out", v: number, inT: number, outT: number): boolean =>
  which === "in" ? v < outT : v > inT;

export function DataBlock({
  t,
  project,
  mediaId,
}: {
  t: TFn;
  project: OpenProject | null;
  mediaId: string | null;
}) {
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
  return (
    <Section title={t("inspector.data")}>
      {!mediaId ? (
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
  );
}

export const watermarkEnabledField = (
  t: TFn,
  value: WatermarkConfig,
  onChange: (patch: Partial<WatermarkConfig>) => void,
): Field => ({
  kind: "check",
  label: t("settings.watermark"),
  value: value.enabled,
  commit: (v) => onChange({ enabled: v }),
});

export const watermarkFields = (
  t: TFn,
  value: WatermarkConfig,
  onChange: (patch: Partial<WatermarkConfig>) => void,
): Field[] => {
  const fields: Field[] = [
    watermarkEnabledField(t, value, onChange),
    { kind: "custom", node: <span className="dim">{t("settings.watermark_hint")}</span> },
  ];
  if (!value.enabled) return fields;
  fields.push(
    { kind: "text", label: t("settings.watermark_image"), value: value.image, disabled: true },
    {
      kind: "buttons",
      items: [
        {
          label: t("settings.watermark_pick"),
          onClick: () => {
            void api
              .pickFile("image")
              .then((path) => {
                if (path) onChange({ image: path });
              })
              .catch(reportError);
          },
        },
      ],
    },
    {
      kind: "slider",
      label: t("settings.watermark_x", Math.round(value.x * 100)),
      value: Math.round(value.x * 100),
      min: 0,
      max: 100,
      step: 1,
      commit: (v) => onChange({ x: v / 100 }),
    },
    {
      kind: "slider",
      label: t("settings.watermark_y", Math.round(value.y * 100)),
      value: Math.round(value.y * 100),
      min: 0,
      max: 100,
      step: 1,
      commit: (v) => onChange({ y: v / 100 }),
    },
    {
      kind: "slider",
      label: t("settings.watermark_scale", Math.round(value.scale * 100)),
      value: Math.round(value.scale * 100),
      min: 2,
      max: 50,
      step: 1,
      commit: (v) => onChange({ scale: v / 100 }),
    },
    {
      kind: "slider",
      label: t("settings.watermark_opacity", Math.round(value.opacity * 100)),
      value: Math.round(value.opacity * 100),
      min: 0,
      max: 100,
      step: 1,
      commit: (v) => onChange({ opacity: v / 100 }),
    },
  );
  return fields;
};

export class TimelineObject implements Inspectable {
  readonly key = "timeline";
  constructor(
    private readonly get: () => TimelineData,
    private readonly on: TimelineIntents,
  ) {}
  get title(): string {
    const d = this.get();
    return d.name || d.t("project.title");
  }
  get subtitle(): string {
    return this.get().t("inspector.timeline");
  }
  fields(): Field[] {
    const d = this.get();
    const fields: Field[] = [
      { kind: "info", label: d.t("inspector.name"), text: d.name },
      {
        kind: "info",
        label: d.t("inspector.contents"),
        text: d.t(
          "inspector.counts",
          d.counts.tracks,
          d.counts.clips,
          d.counts.markers,
          d.counts.imports,
        ),
      },
    ];
    if (d.watermark) {
      fields.push(watermarkEnabledField(d.t, d.watermark, this.on.onChange));
      fields.push({
        kind: "buttons",
        items: [{ label: d.t("inspector.watermark_edit"), onClick: this.on.onEdit }],
      });
    }
    return fields;
  }
}

export class ClipObject implements Inspectable {
  constructor(
    readonly id: string,
    private readonly get: () => ClipData,
    private readonly on: ClipIntents,
  ) {}
  get key(): string {
    return `clip:${this.id}`;
  }
  get title(): string {
    const d = this.get();
    return d.v2 ? (d.v2.name ?? originName(d.project, d.v2.import)) : (d.v1?.name ?? this.id);
  }
  get subtitle(): string {
    return this.get().t("inspector.clip");
  }
  fields(): Field[] {
    const d = this.get();
    const t = d.t;
    const v2 = d.v2;
    const v1 = d.v1;
    const clip = v2 ?? v1;
    const displayName = v2 ? (v2.name ?? originName(d.project, v2.import)) : (v1?.name ?? "");
    const inT = (v2?.in ?? v1?.in ?? 0) as number;
    const outT = (v2?.out ?? v1?.out ?? 0) as number;
    const volume = v2 ? (v2.volume ?? 1) : (v1?.audio.volume ?? 1);
    const text = clip?.text ?? "";
    const windowLive = !!v2 && v2.kind !== "text" && v2.in != null && v2.out != null;
    const setWindow = (which: "in" | "out", v: number) => {
      const c = v2;
      if (!c || c.in == null || c.out == null) return;
      if (!windowOk(which, v, c.in, c.out)) return;
      this.on.setWindow(c.id, c.start, which === "in" ? v : c.in, which === "in" ? c.out : v);
    };
    return [
      v2
        ? {
            kind: "text",
            label: t("inspector.name"),
            value: displayName,
            commit: (v) => this.on.patch(v2.id, { name: v.trim() || null }),
          }
        : { kind: "text", label: t("inspector.name"), value: displayName, disabled: true },
      {
        kind: "time",
        label: t("inspector.in"),
        value: inT,
        disabled: !windowLive,
        commit: (v) => setWindow("in", v),
      },
      {
        kind: "time",
        label: t("inspector.out"),
        value: outT,
        disabled: !windowLive,
        commit: (v) => setWindow("out", v),
      },
      {
        kind: "slider",
        label: t("inspector.volume"),
        value: volume,
        min: 0,
        max: 2,
        step: 0.05,
        disabled: !v2 || v2.kind === "text",
        commit: (v) => {
          if (v2) this.on.patch(v2.id, { volume: v });
        },
      },
      {
        kind: "buttons",
        items: [
          {
            label: t("timeline.crop"),
            disabled: !v2 || (v2.kind !== "video" && v2.kind !== "image"),
            onClick: () => {
              if (v2) this.on.crop(v2.id);
            },
          },
          {
            label: t("timeline.crop_reset"),
            disabled: !v2 || !v2.crop,
            onClick: () => {
              if (v2) this.on.patch(v2.id, { crop: null });
            },
          },
        ],
      },
      { kind: "info", label: t("inspector.text"), text },
      {
        kind: "custom",
        node: <DataBlock t={t} project={d.project} mediaId={clip?.import ?? null} />,
      },
    ];
  }
}

export class TrackObject implements Inspectable {
  constructor(
    readonly id: string,
    private readonly get: () => TrackData,
  ) {}
  get key(): string {
    return `track:${this.id}`;
  }
  get title(): string {
    const d = this.get();
    return d.track?.name ?? this.id;
  }
  get subtitle(): string {
    return this.get().t("inspector.track");
  }
  fields(): Field[] {
    const d = this.get();
    return [
      { kind: "info", label: d.t("inspector.name"), text: d.track?.name ?? "" },
      {
        kind: "check",
        label: d.t("inspector.mute"),
        value: d.track?.muted ?? false,
        disabled: true,
      },
    ];
  }
}

export class WatermarkObject implements Inspectable {
  readonly key = "watermark";
  constructor(
    private readonly get: () => WatermarkData,
    private readonly on: WatermarkIntents,
  ) {}
  get title(): string {
    return this.get().t("settings.watermark");
  }
  get subtitle(): string | undefined {
    const d = this.get();
    return d.value?.image ? basename(d.value.image) : undefined;
  }
  fields(): Field[] {
    const d = this.get();
    return d.value ? watermarkFields(d.t, d.value, this.on.onChange) : [];
  }
}

export class ImportObject implements Inspectable {
  constructor(
    readonly id: string,
    private readonly get: () => ImportData,
  ) {}
  get key(): string {
    return `import:${this.id}`;
  }
  get title(): string {
    const d = this.get();
    return d.record ? basename(d.record.origin) : this.id;
  }
  get subtitle(): string | undefined {
    const d = this.get();
    return d.record ? d.t(`project.kind_${d.record.kind}`) : undefined;
  }
  fields(): Field[] {
    const d = this.get();
    const t = d.t;
    const record = d.record;
    if (!record) return [];
    const parent = d.project?.file.imports.find((i) => i.id === record.parent) ?? null;
    return [
      { kind: "info", label: t("inspector.kind"), text: t(`project.kind_${record.kind}`) },
      { kind: "info", label: t("inspector.origin"), text: record.origin },
      {
        kind: "info",
        label: t("inspector.snapshot"),
        text: record.snapshot ?? t("project.by_reference"),
      },
      {
        kind: "info",
        label: t("inspector.parent"),
        text: parent ? basename(parent.origin) : "",
      },
      {
        kind: "custom",
        node: <DataBlock t={t} project={d.project} mediaId={record.id} />,
      },
    ];
  }
}

export class MarkerObject implements Inspectable {
  constructor(
    readonly id: string,
    private readonly get: () => MarkerData,
  ) {}
  get key(): string {
    return `marker:${this.id}`;
  }
  get title(): string {
    const d = this.get();
    return d.marker ? (d.marker.note || fmtShort(d.marker.t)) : this.id;
  }
  get subtitle(): string {
    return this.get().t("inspector.marker");
  }
  fields(): Field[] {
    const d = this.get();
    const t = d.t;
    const marker = d.marker;
    const flag = marker ? d.flags.find((f) => f.id === marker.flag) : undefined;
    return [
      { kind: "time", label: t("inspector.time"), value: marker?.t ?? 0, disabled: true },
      {
        kind: "info",
        label: t("inspector.flag"),
        text: marker ? (flag ? `${flag.emoji} ${flag.name}` : marker.flag) : "",
      },
      { kind: "info", label: t("inspector.note"), text: marker?.note ?? "" },
    ];
  }
}

export class QueueClipObject implements Inspectable {
  constructor(
    readonly id: string,
    private readonly get: () => QueueClipData,
    private readonly on: QueueIntents,
  ) {}
  get key(): string {
    return `queue:${this.id}`;
  }
  get title(): string {
    const d = this.get();
    return d.clips.find((c) => c.id === this.id)?.name ?? this.id;
  }
  get subtitle(): string {
    return this.get().t("inspector.queue_clip");
  }
  fields(): Field[] {
    const d = this.get();
    const t = d.t;
    const clip = d.clips.find((c) => c.id === this.id) ?? null;
    const patch = (update: Partial<Clip>) => {
      this.on.onChange(d.clips.map((c) => (c.id === this.id ? { ...c, ...update } : c)));
    };
    return [
      {
        kind: "text",
        label: t("inspector.name"),
        value: clip?.name ?? "",
        commit: (v) => patch({ name: v }),
      },
      {
        kind: "time",
        label: t("inspector.in"),
        value: clip?.in ?? 0,
        commit: (v) => {
          if (clip && windowOk("in", v, clip.in, clip.out)) patch({ in: v });
        },
      },
      {
        kind: "time",
        label: t("inspector.out"),
        value: clip?.out ?? 0,
        commit: (v) => {
          if (clip && windowOk("out", v, clip.in, clip.out)) patch({ out: v });
        },
      },
      {
        kind: "text",
        label: t("inspector.flag"),
        value: clip?.flag ?? "",
        commit: (v) => patch({ flag: v.trim() || null }),
      },
    ];
  }
}
