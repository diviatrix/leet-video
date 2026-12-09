import { useEffect, useMemo, useRef, useState } from "react";
import type { TFn } from "./i18n";
import type { AiModel } from "./types";

export default function ModelPicker({
  t,
  value,
  onChange,
  models,
}: {
  t: TFn;
  value: string;
  onChange: (value: string) => void;
  models: AiModel[];
}) {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const root = useRef<HTMLDivElement>(null);
  const firstModels = useRef(true);

  useEffect(() => {
    if (firstModels.current) {
      firstModels.current = false;
      return;
    }
    if (models.length > 0) setOpen(true);
  }, [models]);

  useEffect(() => {
    const onDown = (e: MouseEvent) => {
      if (root.current && !root.current.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("mousedown", onDown);
    return () => document.removeEventListener("mousedown", onDown);
  }, []);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return models;
    return models.filter(
      (m) =>
        m.id.toLowerCase().includes(q) || (m.name ?? "").toLowerCase().includes(q),
    );
  }, [models, query]);

  return (
    <div className="model-picker" ref={root}>
      <input
        value={value}
        placeholder={t("settings.ai_model_placeholder")}
        onFocus={() => setOpen(true)}
        onChange={(e) => onChange(e.target.value)}
      />
      {open && (
        <div className="model-picker-list">
          <input
            className="model-picker-search"
            value={query}
            autoFocus
            placeholder={t("settings.ai_model_search")}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Escape") setOpen(false);
              if (e.key === "Enter" && filtered[0]) {
                onChange(filtered[0].id);
                setOpen(false);
              }
            }}
          />
          {filtered.length === 0 ? (
            <div className="model-picker-item dim">{t("settings.ai_no_models")}</div>
          ) : (
            filtered.map((m) => (
              <button
                type="button"
                key={m.id}
                className={m.id === value ? "model-picker-item active" : "model-picker-item"}
                onClick={() => {
                  onChange(m.id);
                  setOpen(false);
                }}
              >
                <span className="model-picker-id">{m.id}</span>
                {m.name && m.name !== m.id && <span className="dim">{m.name}</span>}
                {(m.price_in || m.price_out) && (
                  <span className="model-picker-price">
                    {[
                      m.price_in && `${t("settings.ai_price_in")} ${m.price_in}`,
                      m.price_out && `${t("settings.ai_price_out")} ${m.price_out}`,
                    ]
                      .filter(Boolean)
                      .join(" · ")}
                  </span>
                )}
              </button>
            ))
          )}
        </div>
      )}
    </div>
  );
}
