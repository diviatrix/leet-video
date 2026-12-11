import { api } from "./api";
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
  onRender: () => void;
  onRenderFull: () => void;
  onExportProject: () => void;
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
    <input
      className="time-input small"
      defaultValue={fmtHms(clip[key])}
      key={`${clip.id}-${key}-${clip[key]}`}
      onBlur={(e) => {
        const parsed = parseHms(e.target.value);
        if (parsed === null) return;
        if (key === "in" && parsed < clip.out) patch(clip.id, { in: parsed });
        if (key === "out" && parsed > clip.in) patch(clip.id, { out: parsed });
      }}
    />
  );
  return (
    <div className="panel">
      <div className="panel-head">
        <span>{t("clips.title", clips.length)}</span>
        <button className="primary" onClick={props.onRender} disabled={props.rendering}>
          {t("clips.render")}
        </button>
        <button onClick={props.onRenderFull} disabled={props.rendering}>
          {t("clips.render_full")}
        </button>
        <button onClick={props.onExportProject}>{t("clips.export_project")}</button>
        {props.rendering && <button onClick={props.onCancel}>{t("clips.cancel")}</button>}
      </div>
      <div className="panel-body">
        {clips.length === 0 && <div className="dim pad">{t("clips.empty")}</div>}
        {clips.map((clip) => (
          <div
            key={clip.id}
            className={"row clip-row" + (clip.enabled ? "" : " disabled")}
            data-current={(props.currentTime >= clip.in && props.currentTime < clip.out) || undefined}
          >
            <input
              type="checkbox"
              checked={clip.enabled}
              title={t("clips.included")}
              onChange={(e) => patch(clip.id, { enabled: e.target.checked })}
            />
            <input
              className="name-input"
              value={clip.name}
              onChange={(e) => patch(clip.id, { name: e.target.value })}
            />
            <span className="dim">in</span>
            {timeField(clip, "in")}
            <span className="dim">out</span>
            {timeField(clip, "out")}
            <button
              className="icon-btn"
              title={t("clips.delete")}
              onClick={() => props.onChange(clips.filter((c) => c.id !== clip.id))}
            >
              ✕
            </button>
            <div className="crop-row">
              <span className="dim">{t("clips.crop")}</span>
              {(["x", "y", "w", "h"] as const).map((field) => (
                <label key={field}>
                  {field}
                  <input
                    type="number"
                    min={0}
                    value={clip.crop?.[field] ?? 0}
                    onChange={(e) => patchCrop(clip.id, field, Math.max(0, Number(e.target.value)))}
                  />
                </label>
              ))}
              <label>
                <input
                  type="checkbox"
                  checked={clip.crop !== null}
                  onChange={(e) =>
                    patch(clip.id, { crop: e.target.checked ? { x: 0, y: 0, w: 640, h: 360 } : null })
                  }
                />
                {t("clips.crop_enabled")}
              </label>
            </div>
            <div className="audio-row">
              <span className="dim">{t("clips.audio")}</span>
              <label>
                {t("clips.audio_volume", Math.round(clip.audio.volume * 100))}
                <input
                  type="range"
                  min={0}
                  max={200}
                  value={Math.round(clip.audio.volume * 100)}
                  disabled={clip.audio.mute}
                  onChange={(e) => patchAudio(clip.id, { volume: Number(e.target.value) / 100 })}
                />
              </label>
              <label>
                <input
                  type="checkbox"
                  checked={clip.audio.mute}
                  onChange={(e) => patchAudio(clip.id, { mute: e.target.checked })}
                />
                {t("clips.audio_mute")}
              </label>
              <label>
                <input
                  type="checkbox"
                  checked={clip.audio.duck !== null}
                  onChange={(e) =>
                    patchAudio(clip.id, {
                      duck: e.target.checked ? { level: 0.2, window: 3 } : null,
                    })
                  }
                />
                {t("clips.audio_duck")}
              </label>
              {clip.audio.duck && (
                <>
                  <label>
                    {t("clips.audio_duck_level", Math.round(clip.audio.duck.level * 100))}
                    <input
                      type="range"
                      min={0}
                      max={100}
                      value={Math.round(clip.audio.duck.level * 100)}
                      onChange={(e) =>
                        patchAudio(clip.id, {
                          duck: { ...clip.audio.duck!, level: Number(e.target.value) / 100 },
                        })
                      }
                    />
                  </label>
                  <label>
                    {t("clips.audio_duck_window", clip.audio.duck.window)}
                    <input
                      type="range"
                      min={0}
                      max={10}
                      step={0.5}
                      value={clip.audio.duck.window}
                      onChange={(e) =>
                        patchAudio(clip.id, {
                          duck: { ...clip.audio.duck!, window: Number(e.target.value) },
                        })
                      }
                    />
                  </label>
                </>
              )}
              <button
                onClick={() => {
                  if (clip.audio.replace) {
                    patchAudio(clip.id, { replace: null });
                    return;
                  }
                  void api.pickFile("audio").then((path) => {
                    if (path) patchAudio(clip.id, { replace: path });
                  });
                }}
              >
                {clip.audio.replace ? t("clips.audio_replace_clear") : t("clips.audio_replace")}
              </button>
            </div>
          </div>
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
              <div className="row">
                <span className="ok">{t("clips.done_count", props.report.outputs.length)}</span>
                <button
                  onClick={() =>
                    void api.openFolder(props.report!.outputs[0]).catch((e) => alert(String(e)))
                  }
                >
                  {t("clips.open_folder")}
                </button>
              </div>
            )}
            {props.report.errors.map(([name, message]) => (
              <div key={name} className="bad">
                {name}: {message}
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
