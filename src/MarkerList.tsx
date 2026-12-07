import { useState } from "react";
import type { TFn } from "./i18n";
import type { FlagDef, Marker } from "./types";
import { fmtHms, parseHms } from "./time";

interface Props {
  t: TFn;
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
  const { t, markers, flags, selectedId } = props;
  const [timeDraft, setTimeDraft] = useState<Record<string, string>>({});

  const flagById = new Map(flags.map((f) => [f.id, f]));

  return (
    <div className="panel">
      <div className="panel-head">
        <span>{t("markers.title", markers.length)}</span>
        <button onClick={props.onAdd}>{t("markers.add")}</button>
      </div>
      <div className="panel-body">
        {markers.length === 0 && <div className="dim pad">{t("markers.empty")}</div>}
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
                  const parsed = parseHms(e.target.value);
                  if (parsed === null) {
                    setTimeDraft((d) => {
                      const { [m.id]: _drop, ...rest } = d;
                      return rest;
                    });
                  } else {
                    props.onPatch(m.id, { t: parsed });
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
                {!known && <option value="">{t("markers.deleted_flag")}</option>}
                {flags.map((f) => (
                  <option key={f.id} value={f.id}>
                    {f.emoji} {f.name}
                  </option>
                ))}
              </select>
              <input
                className="note-input"
                placeholder={t("markers.note")}
                value={m.note}
                onClick={(e) => e.stopPropagation()}
                onChange={(e) => props.onPatch(m.id, { note: e.target.value })}
              />
              <button
                className="icon-btn"
                title={t("markers.delete")}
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
