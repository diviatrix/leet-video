// Вкладка «APM» настроек: тогглы мыши/клавиатуры, таблица исключённых
// приложений (Telegram/Discord по умолчанию — их можно удалять) и кнопка
// «Клавиши» — окно с 104-клавишной клавиатурой и профилями (KeyboardPicker).
import { useState } from "react";
import KeyboardPicker from "./KeyboardPicker";
import type { ApmConfig, ApmKeyProfile } from "./types";

interface Props {
  apm: ApmConfig;
  onChange: (apm: ApmConfig) => void;
}

const PROFILE_NAME: Record<ApmKeyProfile, string> = {
  custom: "кастомный",
  fps: "FPS",
  moba: "MOBA",
};

export default function ApmSettings({ apm, onChange }: Props) {
  const [pickerOpen, setPickerOpen] = useState(false);
  const [newApp, setNewApp] = useState("");

  const addApp = () => {
    const name = newApp.trim();
    if (!name) return;
    if (apm.excluded_apps.some((a) => a.toLowerCase() === name.toLowerCase())) return;
    onChange({ ...apm, excluded_apps: [...apm.excluded_apps, name] });
    setNewApp("");
  };

  return (
    <section>
      <h3>APM (запись действий в таймлайн)</h3>
      <div className="form-row">
        <label className="switch">
          <input
            type="checkbox"
            checked={apm.keyboard}
            onChange={(e) => onChange({ ...apm, keyboard: e.target.checked })}
          />
          <span className="switch-track" />
          Клавиатура
        </label>
        <label className="switch">
          <input
            type="checkbox"
            checked={apm.mouse}
            onChange={(e) => onChange({ ...apm, mouse: e.target.checked })}
          />
          <span className="switch-track" />
          Мышь
        </label>
      </div>

      <h4>Исключённые приложения</h4>
      <p className="dim">
        Действия в окнах этих приложений не считаются (сопоставление по классу и заголовку окна).
      </p>
      <table className="app-table">
        <tbody>
          {apm.excluded_apps.map((app, i) => (
            <tr key={`${app}-${i}`}>
              <td>{app}</td>
              <td className="cell-btn">
                <button
                  className="icon-btn"
                  title="Убрать из исключений"
                  onClick={() =>
                    onChange({ ...apm, excluded_apps: apm.excluded_apps.filter((_, j) => j !== i) })
                  }
                >
                  ✕
                </button>
              </td>
            </tr>
          ))}
          {apm.excluded_apps.length === 0 && (
            <tr>
              <td className="dim">список пуст</td>
              <td />
            </tr>
          )}
        </tbody>
      </table>
      <div className="form-row">
        <input
          placeholder="имя приложения"
          value={newApp}
          onChange={(e) => setNewApp(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") addApp();
          }}
        />
        <button type="button" onClick={addApp}>
          Добавить
        </button>
      </div>

      <h4>Клавиши</h4>
      <div className="form-row">
        <button type="button" onClick={() => setPickerOpen(true)}>
          Клавиши
        </button>
        <span className="dim">
          профиль: {PROFILE_NAME[apm.key_profile]} · отслеживается клавиш: {apm.keys.length}
        </span>
      </div>
      <p className="dim">
        Мышь считается всегда целиком (все клики, кроме колеса) — профили и список клавиш
        применяются только к клавиатуре.
      </p>

      {pickerOpen && (
        <KeyboardPicker apm={apm} onChange={onChange} onClose={() => setPickerOpen(false)} />
      )}
    </section>
  );
}
