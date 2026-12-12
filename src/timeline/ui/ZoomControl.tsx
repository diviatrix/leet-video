import type { TFn } from "../../i18n";
import { Button, TextInput } from "../../ui/kit";

interface Props {
  t: TFn;
  pxPerSec: number;
  min: number;
  max: number;
  onChange: (pxPerSec: number) => void;
}

export default function ZoomControl({ t, pxPerSec, min, max, onChange }: Props) {
  const level = Math.round(((Math.log(pxPerSec) - Math.log(min)) / (Math.log(max) - Math.log(min))) * 100);
  return (
    <div className="tl-zoom">
      <span className="dim">{t("timeline.zoom")}</span>
      <TextInput
        type="range"
        min={0}
        max={100}
        value={Math.min(100, Math.max(0, level))}
        aria-label={t("timeline.zoom")}
        onChange={(e) => {
          const v = Number(e.target.value) / 100;
          onChange(Math.exp(Math.log(min) + v * (Math.log(max) - Math.log(min))));
        }}
      />
      <Button onClick={() => onChange(min)}>{t("timeline.zoom_fit")}</Button>
    </div>
  );
}
