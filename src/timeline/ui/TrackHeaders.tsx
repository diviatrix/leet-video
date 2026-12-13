import type { TFn } from "../../i18n";
import type { Track, TrackKind } from "../../types";
import { IconButton } from "../../ui/kit";

interface Props {
  t: TFn;
  tracks: Track[];
  selectedTrackId: string | null;
  onSelectTrack: (id: string | null) => void;
  onAddTrack: (kind: TrackKind) => void;
  onDeleteTrack: (id: string) => void;
  onTrackReorder: (fromIndex: number, toIndex: number) => void;
}

export default function TrackHeaders({
  t,
  tracks,
  selectedTrackId,
  onSelectTrack,
  onAddTrack,
  onDeleteTrack,
  onTrackReorder,
}: Props) {
  return (
    <div className="tl-heads">
      <div className="tl-heads-top">
        <IconButton title={t("tracks.add_audio")} onClick={() => onAddTrack("audio")}>
          +♪
        </IconButton>
        <IconButton title={t("tracks.add_video")} onClick={() => onAddTrack("video")}>
          +▣
        </IconButton>
      </div>
      {tracks.map((tr, i) => (
        <div
          key={tr.id}
          className="tl-head"
          data-active={selectedTrackId === tr.id || undefined}
          draggable
          onDragStart={(e) => e.dataTransfer.setData("application/x-leet-index", String(i))}
          onDragOver={(e) => {
            if (e.dataTransfer.types.includes("application/x-leet-index")) e.preventDefault();
          }}
          onDrop={(e) => {
            const raw = e.dataTransfer.getData("application/x-leet-index");
            if (!raw) return;
            e.preventDefault();
            const from = Number(raw);
            if (Number.isInteger(from) && from !== i) onTrackReorder(from, i);
          }}
        >
          <span
            className="tl-head-name"
            title={tr.name}
            onClick={() => onSelectTrack(tr.id)}
          >
            {tr.name}
          </span>
          <span className="dim">{tr.kind === "audio" ? "♪" : "▣"}</span>
          <IconButton title={t("tracks.move_up")} disabled={i === 0} onClick={() => onTrackReorder(i, i - 1)}>
            ↑
          </IconButton>
          <IconButton
            title={t("tracks.move_down")}
            disabled={i >= tracks.length - 1}
            onClick={() => onTrackReorder(i, i + 1)}
          >
            ↓
          </IconButton>
          <IconButton title={t("tracks.delete")} onClick={() => onDeleteTrack(tr.id)}>
            ✕
          </IconButton>
        </div>
      ))}
    </div>
  );
}
