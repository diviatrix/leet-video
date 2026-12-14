import type { TFn } from "./i18n";
import { renderField } from "./inspect/fields";
import type { Inspectable } from "./inspect/objects";

interface Props {
  t: TFn;
  object: Inspectable | null;
}

export default function Inspector({ t, object }: Props) {
  return (
    <div className="inspector">
      <div className="inspector-head">
        <span>{object?.title ?? t("inspector.title")}</span>
        <span className="dim">{object?.subtitle}</span>
      </div>
      {object?.fields().map(renderField)}
    </div>
  );
}
