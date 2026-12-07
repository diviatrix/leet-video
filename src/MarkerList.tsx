// Список маркеров: переход по клику, правка таймкода/флага/подписи, удаление.
import { useState } from "react";
import type { FlagDef, Marker } from "./types";
import { fmtHms, parseHms } from "./time";

interface Props {
  markers: Marker[];
  flags: FlagDef[];
  selectedId: string | null;
  onSeek: (t: number) => void;
  onSelect: (id: string) => void;
  onPatch: (id: string, patch: Partial<Marker>) => void;
  onDelete: (id: string) => void;
  onAdd: () => void;
}

export default function MarkerList(props: Props) {
  const { markers, flags, selectedId } = props;
  const [timeDraft, setTimeDraft] = useState<Record<string, string>>({});

  const flagById = new Map(flags.map((f) => [f.id, f]));

  return (
    <div className="panel">
      <div className="panel-head">
        <span>🚩 Маркеры ({markers.length})</span>
        <button onClick={props.onAdd}>+ в текущей позиции</button>
      </div>
      <div className="panel-body">
        {markers.length === 0 && <div className="dim pad">Маркеров нет. Поставьте флаг хоткеем или кнопкой.</div>}
        {markers.map((m) => {
          const flag = flagById.get(m.flag);
          const known = Boolean(flag);
          return (
            <div
              key={m.id}
              className={"row marker-row" + (m.id === selectedId ? " selected" : "") + (known ? "" : " unknown")}
              onClick={() => {
                props.onSelect(m.id);
                props.onSeek(m.t);
              }}
            >
              <span className="emoji">{flag?.emoji ?? "❓"}</span>
              <input
                className="time-input"
                value={timeDraft[m.id] ?? fmtHms(m.t)}
                onChange={(e) => setTimeDraft((d) => ({ ...d, [m.id]: e.target.value }))}
                onBlur={(e) => {
                  const t = parseHms(e.target.value);
                  if (t === null) {
                    setTimeDraft((d) => {
                      const { [m.id]: _drop, ...rest } = d;
                      return rest;
                    });
                  } else {
                    props.onPatch(m.id, { t });
                    setTimeDraft((d) => {
                      const { [m.id]: _drop, ...rest } = d;
                      return rest;
                    });
                  }
                }}
                onClick={(e) => e.stopPropagation()}
              />
              <select
                value={known ? m.flag : ""}
                onClick={(e) => e.stopPropagation()}
                onChange={(e) => props.onPatch(m.id, { flag: e.target.value })}
              >
                {!known && <option value="">? (флаг удалён)</option>}
                {flags.map((f) => (
                  <option key={f.id} value={f.id}>
                    {f.emoji} {f.name}
                  </option>
                ))}
              </select>
              <input
                className="note-input"
                placeholder="подпись"
                value={m.note}
                onClick={(e) => e.stopPropagation()}
                onChange={(e) => props.onPatch(m.id, { note: e.target.value })}
              />
              <button
                className="icon-btn"
                title="Удалить маркер"
                onClick={(e) => {
                  e.stopPropagation();
                  props.onDelete(m.id);
                }}
              >
                ✕
              </button>
            </div>
          );
        })}
      </div>
    </div>
  );
}
