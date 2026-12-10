import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "./api";
import type { TFn } from "./i18n";
import type { AudioDevice, MicConfig, TrackerStatus } from "./types";
interface Props {
  t: TFn;
  mic: MicConfig;
  onChange: (mic: MicConfig) => void;
}
export default function MicSettings({ t, mic, onChange }: Props) {
  const [devices, setDevices] = useState<AudioDevice[]>([]);
  const [level, setLevel] = useState(0);
  const [active, setActive] = useState(false);
  const refresh = () => {
    void api
      .audioDevices()
      .then(setDevices)
      .catch(() => setDevices([]));
  };
  useEffect(() => {
    refresh();
    const un = listen<TrackerStatus>("tracker-status", (e) => {
      setLevel(e.payload.mic_level);
      setActive(e.payload.mic_active);
    });
    return () => {
      void un.then((f) => f());
    };
  }, []);
  return (
    <section>
      <h3>{t("mic.title")}</h3>
      <div className="form-col">
        <label className="checkbox-field">
          <input
            type="checkbox"
            checked={mic.enabled}
            onChange={(e) => onChange({ ...mic, enabled: e.target.checked })}
          />
          <span className="field-label">{t("mic.enable")}</span>
          <span className="dim">{t("mic.enable_hint")}</span>
        </label>
        <div className="field">
          <span className="field-label">{t("mic.device")}</span>
          <div className="field-row">
            <select
              value={mic.device_id}
              disabled={!mic.enabled}
              onChange={(e) => onChange({ ...mic, device_id: e.target.value })}
            >
              <option value="">{t("mic.device_default")}</option>
              {devices.map((d) => (
                <option key={d.id} value={d.id}>
                  {d.name}
                </option>
              ))}
            </select>
            <button type="button" onClick={refresh}>
              {t("mic.refresh")}
            </button>
            {devices.length === 0 && <span className="dim">{t("mic.no_devices")}</span>}
          </div>
        </div>
        <div className="field">
          <span className="field-label">{t("mic.level")}</span>
          <div className="field-row">
            <meter className="mic-meter" min={0} max={1} value={level} />
            <span className="dim">
              {mic.enabled && active ? t("mic.listening") : t("mic.off")}
            </span>
          </div>
        </div>
      </div>
    </section>
  );
}
