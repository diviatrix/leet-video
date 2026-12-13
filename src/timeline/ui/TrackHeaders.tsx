import type { TFn } from "../../i18n";
import type { TrackKind } from "../../types";
import { IconButton } from "../../ui/kit";

export interface HeaderRow {
  id: string;
  name: string;
  kind: "video" | "audio" | "info";
  muted: boolean;
}

interface Props {
  t: TFn;
  rows: HeaderRow[];
  selectedTrackId: string | null;
  onSelectTrack: (id: string | null) => void;
  onAddTrack?: (kind: TrackKind) => void;
  onDeleteTrack?: (id: string) => void;
  onTrackReorder?: (fromIndex: number, toIndex: number) => void;
}

const kindIcon = (kind: HeaderRow["kind"]) => (kind === "audio" ? "♪" : kind === "info" ? "ℹ" : "▣");

export default function TrackHeaders({
  t,
  rows,
  selectedTrackId,
  onSelectTrack,
  onAddTrack,
  onDeleteTrack,
  onTrackReorder,
}: Props) {
  return (
    <div className="tl-heads">
      {onAddTrack && (
        <div className="tl-heads-top">
          <IconButton title={t("tracks.add_audio")} onClick={() => onAddTrack("audio")}>
            +♪
          </IconButton>
          <IconButton title={t("tracks.add_video")} onClick={() => onAddTrack("video")}>
            +▣
          </IconButton>
        </div>
      )}
      {rows.map((tr, i) => (
        <div
          key={tr.id}
          className="tl-head"
          data-active={selectedTrackId === tr.id || undefined}
          data-muted={tr.muted || undefined}
          data-kind={tr.kind}
          draggable={!!onTrackReorder}
          onDragStart={(e) => e.dataTransfer.setData("application/x-leet-index", String(i))}
          onDragOver={(e) => {
            if (onTrackReorder && e.dataTransfer.types.includes("application/x-leet-index"))
              e.preventDefault();
          }}
          onDrop={(e) => {
            if (!onTrackReorder) return;
            const raw = e.dataTransfer.getData("application/x-leet-index");
            if (!raw) return;
            e.preventDefault();
            const from = Number(raw);
            if (Number.isInteger(from) && from !== i) onTrackReorder(from, i);
          }}
        >
          <span className="tl-head-name" title={tr.name} onClick={() => onSelectTrack(tr.id)}>
            {tr.name}
          </span>
          <span className="dim">{kindIcon(tr.kind)}</span>
          {tr.muted && (
            <span className="dim" title={t("tracks.mute")}>
              🔇
            </span>
          )}
          {onTrackReorder && (
            <IconButton
              title={t("tracks.move_up")}
              disabled={i === 0}
              onClick={() => onTrackReorder(i, i - 1)}
            >
              ↑
            </IconButton>
          )}
          {onTrackReorder && (
            <IconButton
              title={t("tracks.move_down")}
              disabled={i >= rows.length - 1}
              onClick={() => onTrackReorder(i, i + 1)}
            >
              ↓
            </IconButton>
          )}
          {onDeleteTrack && (
            <IconButton title={t("tracks.delete")} onClick={() => onDeleteTrack(tr.id)}>
              ✕
            </IconButton>
          )}
        </div>
      ))}
    </div>
  );
}
