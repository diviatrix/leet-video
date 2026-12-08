import type { TFn } from "./i18n";
import type { DynSample, DynamicProgress } from "./types";

interface Props {
  t: TFn;
  samples: DynSample[];
  processing: boolean;
  progress: DynamicProgress | null;
  error: string | null;
  cancelled: boolean;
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
  onProcess,
  onCancel,
}: Props) {
  const pct =
    progress && progress.total > 0
      ? Math.round((progress.done / progress.total) * 100)
      : 0;

  return (
    <section className="video-dynamic">
      <h3>{t("dynamic.title")}</h3>
      <p className="dim">{t("dynamic.subtitle")}</p>
      {processing ? (
        <>
          <div className="progress">
            <div className="progress-fill" style={{ width: `${pct}%` }} />
          </div>
          <div className="form-row">
            <span className="dim">{t("dynamic.processing", pct)}</span>
            <button type="button" onClick={onCancel}>
              {t("dynamic.cancel")}
            </button>
          </div>
        </>
      ) : (
        <div className="form-row">
          {samples.length > 0 ? (
            <span className="ok">{t("dynamic.ready", samples.length)}</span>
          ) : (
            <span className="dim">
              {cancelled ? t("dynamic.cancelled") : t("dynamic.not_processed")}
            </span>
          )}
          <button type="button" className="primary" onClick={onProcess}>
            {samples.length > 0 ? t("dynamic.reprocess") : t("dynamic.process")}
          </button>
        </div>
      )}
      {error && <div className="bad">{t("dynamic.error", error)}</div>}
    </section>
  );
}
