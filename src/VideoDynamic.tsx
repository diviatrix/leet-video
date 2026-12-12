import type { TFn } from "./i18n";
import { Button, Notice, Row } from "./ui/kit";
import type { DynSample, DynamicConfig, DynamicProgress } from "./types";
import DynamicSettings from "./DynamicSettings";
import WorkProgress from "./WorkProgress";
interface Props {
  t: TFn;
  samples: DynSample[];
  processing: boolean;
  progress: DynamicProgress | null;
  error: string | null;
  cancelled: boolean;
  stale: boolean;
  dynamic: DynamicConfig;
  onDynamicChange: (value: DynamicConfig) => void;
  onProcess: () => void;
  onCancel: () => void;
}
export default function VideoDynamic({
  t,
  samples,
  processing,
  progress,
  error,
  cancelled,
  stale,
  dynamic,
  onDynamicChange,
  onProcess,
  onCancel,
}: Props) {
  const pct = progress ? Math.min(100, Math.max(0, Math.round(progress.percent))) : 0;
  const stageLabel =
    progress?.stage === "frames" ? t("dynamic.stage_frames") : t("dynamic.stage_analyze");
  return (
    <section className="video-dynamic">
      <h3>{t("dynamic.title")}</h3>
      <p className="dim">{t("dynamic.subtitle")}</p>
      {processing ? (
        <>
          <WorkProgress label={`${t("dynamic.processing", pct)} · ${stageLabel}`} value={pct} />
          <Row>
            <Button onClick={onCancel}>
              {t("dynamic.cancel")}
            </Button>
          </Row>
        </>
      ) : (
        <>
          {stale && samples.length > 0 && (
            <p className="dim">{t("dynamic.stale")}</p>
          )}
          <DynamicSettings t={t} value={dynamic} onChange={onDynamicChange} />
          <Row>
            {samples.length > 0 ? (
            <span className="ok">{t("dynamic.ready", samples.length)}</span>
          ) : (
              <span className="dim">
                {cancelled ? t("dynamic.cancelled") : t("dynamic.not_processed")}
              </span>
            )}
            <Button variant="primary" onClick={onProcess}>
              {samples.length > 0 ? t("dynamic.reprocess") : t("dynamic.process")}
            </Button>
          </Row>
        </>
      )}
      {error && <Notice>{t("dynamic.error", error)}</Notice>}
    </section>
  );
}
