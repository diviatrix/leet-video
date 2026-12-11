import { useState } from "react";
import { api } from "./api";
import type { TFn } from "./i18n";
import type { Track, TrackItem, TrackKind, TrackStatus, TracksFile } from "./types";

interface Props {
  t: TFn;
  projectDir: string;
  tracks: TracksFile;
  statuses: Record<string, TrackStatus>;
  progress: { id: string; percent: number; stage: string } | null;
  onTracksChange: (tracks: TracksFile) => void;
  onStatusChange: (trackId: string, status: TrackStatus) => void;
  selectedItem: { trackId: string; itemId: string } | null;
  onItemChange: (trackId: string, item: TrackItem) => void;
  onItemDelete: (trackId: string, itemId: string) => void;
}

const fileName = (path: string): string => {
  const norm = path.replace(/\\/g, "/");
  const base = norm.slice(norm.lastIndexOf("/") + 1);
  return base.replace(/\.[^.]+$/, "") || base;
};

export default function TracksPanel({
  t,
  projectDir,
  tracks,
  statuses,
  progress,
  onTracksChange,
  onStatusChange,
  selectedItem,
  onItemChange,
  onItemDelete,
}: Props) {
  const selectedTrack = selectedItem
    ? (tracks.tracks.find((tr) => tr.id === selectedItem.trackId) ?? null)
    : null;
  const selectedItemObj =
    selectedTrack && selectedItem
      ? (selectedTrack.items.find((i) => i.id === selectedItem.itemId) ?? null)
      : null;
  const [error, setError] = useState<string | null>(null);

  const save = (next: TracksFile) => {
    setError(null);
    api
      .saveTracks(projectDir, next)
      .then(() => onTracksChange(next))
      .catch((e) => setError(String(e)));
  };

  const addTrack = (kind: TrackKind) => {
    setError(null);
    void api
      .pickFile(kind)
      .then((path) => {
        if (!path) return null;
        return api.addTrack(projectDir, kind, path, fileName(path)).then((next) => {
          onTracksChange(next);
          const added = next.tracks[next.tracks.length - 1];
          void api
            .trackProcess(projectDir, added.id)
            .then((status) => onStatusChange(added.id, status))
            .catch((e) => setError(String(e)));
        });
      })
      .catch((e) => setError(String(e)));
  };

  const move = (index: number, delta: number) => {
    const next = [...tracks.tracks];
    const target = index + delta;
    if (target < 1 || target >= next.length) return;
    [next[index], next[target]] = [next[target], next[index]];
    save({ ...tracks, tracks: next });
  };

  const patch = (id: string, changes: Partial<Track>) => {
    save({
      ...tracks,
      tracks: tracks.tracks.map((tr) => (tr.id === id ? { ...tr, ...changes } : tr)),
    });
  };

  const patchCrop = (id: string, field: "x" | "y" | "w" | "h", value: number) => {
    const track = tracks.tracks.find((tr) => tr.id === id);
    if (!track) return;
    const crop = { x: 0, y: 0, w: 0, h: 0, ...(track.crop ?? {}) };
    crop[field] = value;
    patch(id, { crop });
  };

  const remove = (id: string) => {
    setError(null);
    api
      .deleteTrack(projectDir, id)
      .then((next) => onTracksChange(next))
      .catch((e) => setError(String(e)));
  };

  const analyze = (id: string) => {
    setError(null);
    api
      .trackProcess(projectDir, id)
      .then((status) => onStatusChange(id, status))
      .catch((e) => setError(String(e)));
  };

  const statusLabel = (track: Track): string => {
    if (progress?.id === track.id) return t("tracks.analyzing", progress.percent);
    const status = statuses[track.id];
    if (!status || !status.processed) return t("tracks.not_analyzed");
    return status.stale ? t("tracks.stale") : t("tracks.analyzed");
  };

  return (
    <div className="panel">
      <div className="panel-head">
        <h3>{t("tracks.title")}</h3>
        <div className="form-row">
          <button type="button" onClick={() => addTrack("audio")}>
            {t("tracks.add_audio")}
          </button>
          <button type="button" onClick={() => addTrack("video")}>
            {t("tracks.add_video")}
          </button>
        </div>
      </div>
      <div className="panel-body">
        {error && <div className="bad">{error}</div>}
        {tracks.tracks.map((track, i) => {
          const primary = i === 0;
          return (
            <div className="row marker-row" key={track.id}>
              <span className="emoji">{track.kind === "video" ? "🎬" : "🎵"}</span>
              <input
                className="note-input"
                value={track.name}
                onChange={(e) =>
                  onTracksChange({
                    ...tracks,
                    tracks: tracks.tracks.map((tr) =>
                      tr.id === track.id ? { ...tr, name: e.target.value } : tr,
                    ),
                  })
                }
                onBlur={(e) => patch(track.id, { name: e.target.value.trim() || track.name })}
              />
              <span className="dim">{primary ? t("tracks.primary") : statusLabel(track)}</span>
              {!primary && (
                <>
                  <label className="dim">
                    <input
                      type="checkbox"
                      checked={track.muted}
                      onChange={(e) => patch(track.id, { muted: e.target.checked })}
                    />
                    {t("tracks.mute")}
                  </label>
                  <button type="button" className="icon-btn" title={t("tracks.analyze")} onClick={() => analyze(track.id)}>
                    ▶
                  </button>
                  <button type="button" className="icon-btn" title={t("tracks.up")} onClick={() => move(i, -1)}>
                    ↑
                  </button>
                  <button type="button" className="icon-btn" title={t("tracks.down")} onClick={() => move(i, 1)}>
                    ↓
                  </button>
                  <button type="button" className="icon-btn" title={t("tracks.delete")} onClick={() => remove(track.id)}>
                    ✕
                  </button>
                  {track.kind === "video" && (
                    <div className="crop-row">
                      <span className="dim">{t("tracks.crop")}</span>
                      {(["x", "y", "w", "h"] as const).map((field) => (
                        <label key={field}>
                          {field}
                          <input
                            type="number"
                            min={0}
                            value={track.crop?.[field] ?? 0}
                            onChange={(e) =>
                              patchCrop(track.id, field, Math.max(0, Number(e.target.value)))
                            }
                          />
                        </label>
                      ))}
                      <label>
                        <input
                          type="checkbox"
                          checked={track.crop !== null}
                          onChange={(e) =>
                            patch(track.id, {
                              crop: e.target.checked ? { x: 0, y: 0, w: 640, h: 360 } : null,
                            })
                          }
                        />
                        {t("tracks.crop_enabled")}
                      </label>
                    </div>
                  )}
                </>
              )}
            </div>
          );
        })}
        {selectedTrack && selectedItemObj && (
          <div className="item-editor">
            <div className="field-row">
              <span className="field-label">
                {t(
                  selectedItemObj.kind === "text"
                    ? "overlay.item_text"
                    : selectedItemObj.kind === "audio"
                      ? "overlay.item_audio"
                      : "overlay.item_image",
                )}
              </span>
              <button
                className="icon-btn"
                title={t("overlay.item_delete")}
                onClick={() => onItemDelete(selectedTrack.id, selectedItemObj.id)}
              >
                ✕
              </button>
            </div>
            {selectedItemObj.kind === "text" && (
              <label className="field">
                <span className="field-label">{t("overlay.text")}</span>
                <input
                  value={selectedItemObj.text}
                  onChange={(e) =>
                    onItemChange(selectedTrack.id, { ...selectedItemObj, text: e.target.value })
                  }
                />
              </label>
            )}
            <div className="crop-row">
              {(["start", "end"] as const).map((key) => (
                <label key={key}>
                  {t(`overlay.${key}`)}
                  <input
                    type="number"
                    step={0.1}
                    min={0}
                    value={Math.round(selectedItemObj[key] * 10) / 10}
                    onChange={(e) =>
                      onItemChange(selectedTrack.id, {
                        ...selectedItemObj,
                        [key]: Math.max(0, Number(e.target.value)),
                      })
                    }
                  />
                </label>
              ))}
            </div>
            {selectedItemObj.kind !== "audio" && (
              <div className="crop-row">
                {(["x", "y", "w"] as const).map((key) => (
                  <label key={key}>
                    {key}
                    <input
                      type="range"
                      min={0}
                      max={100}
                      value={Math.round(selectedItemObj[key] * 100)}
                      onChange={(e) =>
                        onItemChange(selectedTrack.id, {
                          ...selectedItemObj,
                          [key]: Number(e.target.value) / 100,
                        })
                      }
                    />
                  </label>
                ))}
                <label>
                  {t("overlay.opacity")}
                  <input
                    type="range"
                    min={0}
                    max={100}
                    value={Math.round(selectedItemObj.opacity * 100)}
                    onChange={(e) =>
                      onItemChange(selectedTrack.id, {
                        ...selectedItemObj,
                        opacity: Number(e.target.value) / 100,
                      })
                    }
                  />
                </label>
              </div>
            )}
            {selectedItemObj.kind === "audio" && (
              <div className="crop-row">
                <label>
                  {t("overlay.volume")}
                  <input
                    type="range"
                    min={0}
                    max={200}
                    value={Math.round(selectedItemObj.volume * 100)}
                    onChange={(e) =>
                      onItemChange(selectedTrack.id, {
                        ...selectedItemObj,
                        volume: Number(e.target.value) / 100,
                      })
                    }
                  />
                </label>
              </div>
            )}
            {selectedItemObj.kind === "text" && (
              <div className="crop-row">
                <label>
                  {t("overlay.size")}
                  <input
                    type="range"
                    min={1}
                    max={50}
                    value={Math.round(selectedItemObj.size * 100)}
                    onChange={(e) =>
                      onItemChange(selectedTrack.id, {
                        ...selectedItemObj,
                        size: Number(e.target.value) / 100,
                      })
                    }
                  />
                </label>
                <label>
                  {t("overlay.color")}
                  <input
                    type="color"
                    value={selectedItemObj.color}
                    onChange={(e) =>
                      onItemChange(selectedTrack.id, {
                        ...selectedItemObj,
                        color: e.target.value,
                      })
                    }
                  />
                </label>
              </div>
            )}
          </div>
        )}
        <div className="dim">{t("tracks.hint")}</div>
        <div className="dim">{t("overlay.hint")}</div>
      </div>
    </div>
  );
}
