import { useEffect, useRef, useState } from "react";
import { convertFileSrc } from "./api";
import type { TFn } from "./i18n";
import { startBoxDrag, type PreviewBox } from "./previewDrag";
import type { Crop, V2Clip } from "./types";
import { Button } from "./ui/kit";

interface Props {
  t: TFn;
  clip: V2Clip;
  mediaPath: string;
  onPatch: (crop: Crop | null) => void;
  onClose: () => void;
}

const FULL_FRAME: PreviewBox = { x: 0, y: 0, w: 1, h: 1 };

export default function CropOverlay({ t, clip, mediaPath, onPatch, onClose }: Props) {
  const rootRef = useRef<HTMLDivElement>(null);
  const [dims, setDims] = useState<{ sw: number; sh: number } | null>(null);
  const [box, setBox] = useState<PreviewBox>(FULL_FRAME);
  const crop = clip.crop ?? null;
  useEffect(() => {
    if (!dims) return;
    setBox(
      crop
        ? { x: crop.x / dims.sw, y: crop.y / dims.sh, w: crop.w / dims.sw, h: crop.h / dims.sh }
        : FULL_FRAME,
    );
  }, [crop, dims]);
  useEffect(() => {
    const el = rootRef.current;
    if (!el || !dims) return;
    el.style.setProperty("--cr-ar", String(dims.sw / dims.sh));
    el.style.setProperty("--cr-x", `${box.x * 100}%`);
    el.style.setProperty("--cr-y", `${box.y * 100}%`);
    el.style.setProperty("--cr-w", `${(box.w ?? 1) * 100}%`);
    el.style.setProperty("--cr-h", `${(box.h ?? 1) * 100}%`);
  }, [box, dims]);
  const readDims = (sw: number, sh: number) => {
    if (sw > 0 && sh > 0) setDims({ sw, sh });
  };
  const commit = (b: PreviewBox) => {
    if (!dims) return;
    setBox(b);
    onPatch({
      x: Math.round(b.x * dims.sw),
      y: Math.round(b.y * dims.sh),
      w: Math.max(1, Math.round((b.w ?? 1) * dims.sw)),
      h: Math.max(1, Math.round((b.h ?? 1) * dims.sh)),
    });
  };
  return (
    <div className="crop-overlay" ref={rootRef}>
      {clip.kind === "video" ? (
        <video
          className="crop-media"
          muted
          src={convertFileSrc(mediaPath)}
          onLoadedMetadata={(e) => {
            const el = e.currentTarget;
            el.currentTime = Math.max(0, clip.in ?? 0);
            readDims(el.videoWidth, el.videoHeight);
          }}
        />
      ) : (
        <img
          className="crop-media"
          alt=""
          src={convertFileSrc(mediaPath)}
          onLoad={(e) => readDims(e.currentTarget.naturalWidth, e.currentTarget.naturalHeight)}
        />
      )}
      <div
        className="crop-box"
        onPointerDown={(e) => startBoxDrag(e, box, "move", setBox, commit)}
      >
        <span
          className="preview-item-resize"
          onPointerDown={(e) => startBoxDrag(e, box, "resize", setBox, commit)}
        />
      </div>
      <div className="crop-bar">
        <Button
          onClick={() => {
            setBox(FULL_FRAME);
            onPatch(null);
          }}
        >
          {t("timeline.crop_reset")}
        </Button>
        <Button onClick={onClose}>{t("timeline.crop_close")}</Button>
      </div>
    </div>
  );
}
