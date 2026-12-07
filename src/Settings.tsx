// Настройки: вкладки «Основные» (OBS, флаги, экспорт) и «APM».
// Флаги: имя/эмодзи/хоткей с перехватом клавиш.
import { useEffect, useState } from "react";
import { api } from "./api";
import ApmSettings from "./ApmSettings";
import type { ApmConfig, Config, FlagDef } from "./types";

// Коды клавиш → токены st-hotkeys::parse_combo (см. docs/schema.md → «Флаг»).
const CODE_TO_TOKEN: Record<string, string> = {
  Escape: "Escape",
  Space: "Space",
  Enter: "Enter",
  Tab: "Tab",
  Backspace: "Backspace",
  Minus: "Minus",
  Equal: "Equal",
  Comma: "Comma",
  Period: "Period",
  Slash: "Slash",
  Backquote: "Grave",
};

const MODIFIER_CODES = new Set([
  "ControlLeft", "ControlRight", "AltLeft", "AltRight",
  "ShiftLeft", "ShiftRight", "MetaLeft", "MetaRight",
  "SuperLeft", "SuperRight",
]);

export function comboFromEvent(e: KeyboardEvent): string | null {
  if (MODIFIER_CODES.has(e.code)) return null;
  const parts: string[] = [];
  if (e.ctrlKey) parts.push("Ctrl");
  if (e.altKey) parts.push("Alt");
  if (e.shiftKey) parts.push("Shift");
  if (e.metaKey) parts.push("Super");
  let base: string | null = null;
  if (/^Key[A-Z]$/.test(e.code)) base = e.code.slice(3);
  else if (/^Digit[0-9]$/.test(e.code)) base = e.code.slice(5);
  else if (/^F\d{1,2}$/.test(e.code)) base = e.code;
  else base = CODE_TO_TOKEN[e.code] ?? null;
  if (!base) return null;
  parts.push(base);
  return parts.join("+");
}

interface Props {
  config: Config;
  onClose: (saved: Config | null) => void;
}

export default function Settings({ config, onClose }: Props) {
  const [draft, setDraft] = useState<Config>(() => JSON.parse(JSON.stringify(config)));
  const [tab, setTab] = useState<"general" | "apm">("general");
  const [capturing, setCapturing] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  // Перехват клавиш при записи хоткея.
  useEffect(() => {
    if (!capturing) return;
    const onKey = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.code === "Escape") {
        setCapturing(null);
        return;
      }
      const combo = comboFromEvent(e);
      if (!combo) return;
      setDraft((d) => ({
        ...d,
        flags: d.flags.map((f) => (f.id === capturing ? { ...f, hotkey: combo } : f)),
      }));
      setCapturing(null);
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [capturing]);

  const patchFlag = (id: string, update: Partial<FlagDef>) =>
    setDraft((d) => ({
      ...d,
      flags: d.flags.map((f) => (f.id === id ? { ...f, ...update } : f)),
    }));

  const addFlag = () =>
    setDraft((d) => ({
      ...d,
      flags: [
        ...d.flags,
        {
          id: `flag_${Date.now().toString(36)}`,
          name: "Новый флаг",
          emoji: "⭐",
          hotkey: "",
        },
      ],
    }));

  const save = async () => {
    // id уникальны, хоткеи без конфликтов
    const ids = new Set<string>();
    for (const f of draft.flags) {
      if (!/^[a-z0-9_-]+$/.test(f.id)) {
        setError(`id флага "${f.id}": допустимы только [a-z0-9_-]`);
        return;
      }
      if (ids.has(f.id)) {
        setError(`Повторяющийся id флага: "${f.id}"`);
        return;
      }
      ids.add(f.id);
    }
    const hotkeys = draft.flags.map((f) => f.hotkey.trim().toLowerCase()).filter(Boolean);
    if (new Set(hotkeys).size !== hotkeys.length) {
      setError("У флагов одинаковые хоткеи — исправьте конфликт");
      return;
    }
    try {
      await api.saveConfig(draft);
      onClose(draft);
    } catch (e) {
      setError(String(e));
    }
  };

  return (
    <div className="modal-backdrop" onClick={() => onClose(null)}>
      <div className="modal" onClick={(e) => e.stopPropagation()}>
        <h2>Настройки</h2>

        <div className="tabs">
          <button
            className={tab === "general" ? "tab active" : "tab"}
            onClick={() => setTab("general")}
          >
            Основные
          </button>
          <button className={tab === "apm" ? "tab active" : "tab"} onClick={() => setTab("apm")}>
            APM
          </button>
        </div>

        {tab === "general" && (
          <>
        <section>
          <h3>obs-websocket</h3>
          <div className="form-row">
            <label>
              хост
              <input
                value={draft.obs.host}
                onChange={(e) => setDraft((d) => ({ ...d, obs: { ...d.obs, host: e.target.value } }))}
              />
            </label>
            <label>
              порт
              <input
                type="number"
                value={draft.obs.port}
                onChange={(e) =>
                  setDraft((d) => ({ ...d, obs: { ...d.obs, port: Number(e.target.value) || 4455 } }))
                }
              />
            </label>
            <label>
              пароль
              <input
                type="password"
                value={draft.obs.password}
                onChange={(e) => setDraft((d) => ({ ...d, obs: { ...d.obs, password: e.target.value } }))}
              />
            </label>
          </div>
        </section>

        <section>
          <h3>
            Флаги <button onClick={addFlag}>+ флаг</button>
          </h3>
          {draft.flags.map((f) => (
            <div className="form-row" key={f.id}>
              <input
                className="emoji-input"
                value={f.emoji}
                onChange={(e) => patchFlag(f.id, { emoji: e.target.value })}
              />
              <input
                value={f.name}
                onChange={(e) => patchFlag(f.id, { name: e.target.value })}
              />
              <button
                className={capturing === f.id ? "recording" : ""}
                onClick={() => setCapturing(capturing === f.id ? null : f.id)}
              >
                {capturing === f.id ? "нажмите клавиши… (Esc — отмена)" : f.hotkey || "назначить хоткей"}
              </button>
              <button
                className="icon-btn"
                title="Удалить флаг"
                onClick={() => setDraft((d) => ({ ...d, flags: d.flags.filter((x) => x.id !== f.id) }))}
              >
                ✕
              </button>
            </div>
          ))}
        </section>

        <section>
          <h3>Экспорт</h3>
          <div className="form-row">
            <label>
              папка сохранения клипов (пусто = рядом с видео в /clips)
              <div className="row">
                <input
                  value={draft.export.dir}
                  placeholder="например, ~/Videos/clips"
                  onChange={(e) => setDraft((d) => ({ ...d, export: { ...d.export, dir: e.target.value } }))}
                />
                <button
                  type="button"
                  onClick={() =>
                    void api.pickFolder().then((p) => {
                      if (p) setDraft((d) => ({ ...d, export: { ...d.export, dir: p } }));
                    })
                  }
                >
                  Выбрать…
                </button>
                <button
                  type="button"
                  onClick={() => setDraft((d) => ({ ...d, export: { ...d.export, dir: "" } }))}
                >
                  Сбросить
                </button>
              </div>
            </label>
            <label>
              кодек
              <select
                value={draft.export.codec}
                onChange={(e) =>
                  setDraft((d) => ({ ...d, export: { ...d.export, codec: e.target.value as "h264" | "h265" } }))
                }
              >
                <option value="h264">h264</option>
                <option value="h265">h265</option>
              </select>
            </label>
            <label>
              качество энкода: {draft.export.quality}%
              <input
                type="range"
                min={0}
                max={100}
                value={draft.export.quality}
                onChange={(e) =>
                  setDraft((d) => ({
                    ...d,
                    export: { ...d.export, quality: Number(e.target.value) },
                  }))
                }
              />
              <span className="dim">0 = 1000 кбит/с · 100 = битрейт источника</span>
            </label>
            <label>
              контейнер
              <select
                value={draft.export.container}
                onChange={(e) =>
                  setDraft((d) => ({
                    ...d,
                    export: { ...d.export, container: e.target.value as "mp4" | "mkv" },
                  }))
                }
              >
                <option value="mp4">mp4</option>
                <option value="mkv">mkv</option>
              </select>
            </label>
            <label>
              <input
                type="checkbox"
                checked={draft.export.fast_copy}
                onChange={(e) =>
                  setDraft((d) => ({ ...d, export: { ...d.export, fast_copy: e.target.checked } }))
                }
              />
              fast_copy (быстро, границы по ключевым кадрам)
            </label>
          </div>
        </section>
          </>
        )}

        {tab === "apm" && (
          <ApmSettings
            apm={draft.apm}
            onChange={(apm: ApmConfig) => setDraft((d) => ({ ...d, apm }))}
          />
        )}

        {error && <div className="bad">{error}</div>}

        <div className="modal-actions">
          <button onClick={() => onClose(null)}>Отмена</button>
          <button className="primary" onClick={save}>
            Сохранить
          </button>
        </div>
      </div>
    </div>
  );
}
