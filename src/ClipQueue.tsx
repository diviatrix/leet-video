import { api } from "./api";
import { Button, EmptyState, IconButton, isControlClick, ItemRow, Notice, Panel, PanelBody, PanelHead, TextInput } from "./ui/kit";
import type { TFn } from "./i18n";
import type { Clip, ClipAudio, RenderProgress, RenderReport } from "./types";
import { fmtHms, parseHms } from "./time";
interface Props {
  t: TFn;
  currentTime: number;
  clips: Clip[];
  rendering: boolean;
  progress: RenderProgress | null;
  report: RenderReport | null;
  onChange: (clips: Clip[]) => void;
  onSelect: (clip: Clip) => void;
  onRender: () => void;
  onRenderFull: () => void;
  onExportProject: () => void;
  onExportProjectVideo: () => void;
  onCancel: () => void;
}
export default function ClipQueue(props: Props) {
  const { t, clips } = props;
  const pct =
    props.progress && props.progress.duration > 0
      ? Math.min(100, Math.round((props.progress.seconds_done / props.progress.duration) * 100))
      : 0;
  const patch = (id: string, update: Partial<Clip>) =>
    props.onChange(clips.map((c) => (c.id === id ? { ...c, ...update } : c)));
  const patchCrop = (id: string, field: "x" | "y" | "w" | "h", value: number) =>
    props.onChange(
      clips.map((c) => {
        if (c.id !== id) return c;
        const crop = { x: 0, y: 0, w: 0, h: 0, ...(c.crop ?? {}) };
        crop[field] = value;
        return { ...c, crop };
      }),
    );
  const patchAudio = (id: string, update: Partial<ClipAudio>) =>
    props.onChange(
      clips.map((c) =>
        c.id === id ? { ...c, audio: { ...c.audio, ...update } } : c,
      ),
    );
  const timeField = (clip: Clip, key: "in" | "out") => (
    <TextInput defaultValue={fmtHms(clip[key])} key={`${clip.id}-${key}-${clip[key]}`} onBlur={(e) => {
        const parsed = parseHms(e.target.value);
        if (parsed === null) return;
        if (key === "in" && parsed < clip.out) patch(clip.id, { in: parsed });
        if (key === "out" && parsed > clip.in) patch(clip.id, { out: parsed });
      }} />
  );
  return (
    <Panel className="clip-queue">
      <PanelHead>
        <span className="clip-queue-title">{t("clips.title", clips.length)}</span>
        <div className="clip-actions">
          <Button variant="primary" onClick={props.onRender} disabled={props.rendering}>
            {t("clips.render")}
          </Button>
          <Button onClick={props.onRenderFull} disabled={props.rendering}>
            {t("clips.render_full")}
          </Button>
          <Button onClick={props.onExportProject}>{t("clips.export_project")}</Button>
          <Button onClick={props.onExportProjectVideo} disabled={props.rendering}>
            {t("clips.export_project_video")}
          </Button>
          {props.rendering && <Button onClick={props.onCancel}>{t("clips.cancel")}</Button>}
        </div>
      </PanelHead>
      <PanelBody>
        {clips.length === 0 && <EmptyState>{t("clips.empty")}</EmptyState>}
        {clips.map((clip) => (
          <ItemRow
            key={clip.id}
            className="clip-row"
            disabled={!clip.enabled}
            data-current={(props.currentTime >= clip.in && props.currentTime < clip.out) || undefined}
            onClick={(e) => {
              if (!isControlClick(e)) props.onSelect(clip);
            }}
          >
            <TextInput checked={clip.enabled} title={t("clips.included")} onChange={(e) => patch(clip.id, { enabled: e.target.checked })}  type="checkbox"/>
            <TextInput value={clip.name} onChange={(e) => patch(clip.id, { name: e.target.value })} />
            <span className="dim">in</span>
            {timeField(clip, "in")}
            <span className="dim">out</span>
            {timeField(clip, "out")}
            <IconButton title={t("clips.delete")} onClick={() => props.onChange(clips.filter((c) => c.id !== clip.id))}>
              ✕
            </IconButton>
            <div className="crop-row">
              <span className="dim">{t("clips.crop")}</span>
              {(["x", "y", "w", "h"] as const).map((field) => (
                <label key={field}>
                  {field}
                  <TextInput min={0} value={clip.crop?.[field] ?? 0} onChange={(e) => patchCrop(clip.id, field, Math.max(0, Number(e.target.value)))}  type="number"/>
                </label>
              ))}
              <label>
                <TextInput checked={clip.crop !== null} onChange={(e) =>
                    patch(clip.id, { crop: e.target.checked ? { x: 0, y: 0, w: 640, h: 360 } : null })
                  }  type="checkbox"/>
                {t("clips.crop_enabled")}
              </label>
            </div>
            <div className="audio-row">
              <span className="dim">{t("clips.audio")}</span>
              <label>
                {t("clips.audio_volume", Math.round(clip.audio.volume * 100))}
                <TextInput min={0} max={200} value={Math.round(clip.audio.volume * 100)} disabled={clip.audio.mute} onChange={(e) => patchAudio(clip.id, { volume: Number(e.target.value) / 100 })}  type="range"/>
              </label>
              <label>
                <TextInput checked={clip.audio.mute} onChange={(e) => patchAudio(clip.id, { mute: e.target.checked })}  type="checkbox"/>
                {t("clips.audio_mute")}
              </label>
              <label>
                <TextInput checked={clip.audio.duck !== null} onChange={(e) =>
                    patchAudio(clip.id, {
                      duck: e.target.checked ? { level: 0.2, window: 3 } : null,
                    })
                  }  type="checkbox"/>
                {t("clips.audio_duck")}
              </label>
              {clip.audio.duck && (
                <>
                  <label>
                    {t("clips.audio_duck_level", Math.round(clip.audio.duck.level * 100))}
                    <TextInput min={0} max={100} value={Math.round(clip.audio.duck.level * 100)} onChange={(e) =>
                        patchAudio(clip.id, {
                          duck: { ...clip.audio.duck!, level: Number(e.target.value) / 100 },
                        })
                      }  type="range"/>
                  </label>
                  <label>
                    {t("clips.audio_duck_window", clip.audio.duck.window)}
                    <TextInput min={0} max={10} step={0.5} value={clip.audio.duck.window} onChange={(e) =>
                        patchAudio(clip.id, {
                          duck: { ...clip.audio.duck!, window: Number(e.target.value) },
                        })
                      }  type="range"/>
                  </label>
                </>
              )}
              <Button onClick={() => {
                  if (clip.audio.replace) {
                    patchAudio(clip.id, { replace: null });
                    return;
                  }
                  void api.pickFile("audio").then((path) => {
                    if (path) patchAudio(clip.id, { replace: path });
                  });
                }}>
                {clip.audio.replace ? t("clips.audio_replace_clear") : t("clips.audio_replace")}
              </Button>
            </div>
          </ItemRow>
        ))}
        {props.progress && (
          <div className="render-status">
            <div className="render-status-head">
              <span className="render-status-name" title={props.progress.clip_name}>
                {props.progress.clip_name}
              </span>
              <span className="dim">
                {t("clips.render_clip_of", props.progress.clip_index + 1, props.progress.clip_count)}
              </span>
              <span className="spacer" />
              <span className="render-status-pct">{pct}%</span>
            </div>
            <progress className="render-bar" value={pct} max={100} />
            <div className="render-status-times dim">
              {fmtHms(props.progress.seconds_done)} / {fmtHms(props.progress.duration)}
            </div>
          </div>
        )}
        {props.report && (
          <div className="report">
            {props.report.cancelled && <div>{t("clips.cancelled")}</div>}
            {props.report.outputs.length > 0 && (
              <ItemRow>
                <span className="ok">{t("clips.done_count", props.report.outputs.length)}</span>
                <Button onClick={() =>
                    void api.openFolder(props.report!.outputs[0]).catch((e) => alert(String(e)))
                  }>
                  {t("clips.open_folder")}
                </Button>
              </ItemRow>
            )}
            {props.report.errors.map(([name, message]) => (
              <Notice key={name}>
                {name}: {message}
              </Notice>
            ))}
          </div>
        )}
      </PanelBody>
    </Panel>
  );
}
