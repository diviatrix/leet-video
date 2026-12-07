// Очередь клипов: границы in/out, кроп, вкл/выкл, рендер всей очереди.
import { api } from "./api";
import type { Clip, RenderProgress, RenderReport } from "./types";
import { fmtHms, parseHms } from "./time";

interface Props {
  clips: Clip[];
  rendering: boolean;
  progress: RenderProgress | null;
  report: RenderReport | null;
  onChange: (clips: Clip[]) => void;
  onRender: () => void;
  onCancel: () => void;
}

export default function ClipQueue(props: Props) {
  const { clips } = props;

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

  const timeField = (clip: Clip, key: "in" | "out") => (
    <input
      className="time-input small"
      defaultValue={fmtHms(clip[key])}
      key={`${clip.id}-${key}-${clip[key]}`}
      onBlur={(e) => {
        const t = parseHms(e.target.value);
        if (t === null) return;
        if (key === "in" && t < clip.out) patch(clip.id, { in: t });
        if (key === "out" && t > clip.in) patch(clip.id, { out: t });
      }}
    />
  );

  return (
    <div className="panel">
      <div className="panel-head">
        <span>🎬 Клипы ({clips.length})</span>
        <button className="primary" onClick={props.onRender} disabled={props.rendering}>
          Рендер
        </button>
        {props.rendering && <button onClick={props.onCancel}>Отмена</button>}
      </div>
      <div className="panel-body">
        {clips.length === 0 && (
          <div className="dim pad">Очередь пуста. Отметьте in/out и нажмите «+ клип».</div>
        )}
        {clips.map((clip) => (
          <div key={clip.id} className={"row clip-row" + (clip.enabled ? "" : " disabled")}>
            <input
              type="checkbox"
              checked={clip.enabled}
              title="Участвует в рендере"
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
              title="Удалить клип"
              onClick={() => props.onChange(clips.filter((c) => c.id !== clip.id))}
            >
              ✕
            </button>
            <div className="crop-row">
              <span className="dim">кроп:</span>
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
                  onChange={(e) => patch(clip.id, { crop: e.target.checked ? { x: 0, y: 0, w: 640, h: 360 } : null })}
                />
                кроп включён
              </label>
            </div>
          </div>
        ))}

        {props.progress && (
          <div className="progress">
            <div>
              {props.progress.clip_name} ({props.progress.clip_index + 1}/{props.progress.clip_count}){" "}
              {fmtHms(props.progress.seconds_done)} / {fmtHms(props.progress.duration)}
            </div>
            <div className="bar">
              <div
                className="fill"
                style={{
                  width: `${props.progress.duration > 0 ? (props.progress.seconds_done / props.progress.duration) * 100 : 0}%`,
                }}
              />
            </div>
          </div>
        )}

        {props.report && (
          <div className="report">
            {props.report.cancelled && <div>Рендер отменён.</div>}
            {props.report.outputs.length > 0 && (
              <div className="row">
                <span className="ok">Готово файлов: {props.report.outputs.length}</span>
                <button
                  onClick={() =>
                    void api.openFolder(props.report!.outputs[0]).catch((e) => alert(String(e)))
                  }
                >
                  Открыть папку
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
