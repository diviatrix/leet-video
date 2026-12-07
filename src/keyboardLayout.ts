// Раскладка полной 104-клавишной клавиатуры (ANSI) для окна выбора клавиш APM.
// Коды клавиш — DOM KeyboardEvent.code (docs/schema.md → «APM»); ширины —
// в юнитах клавиши (1u — обычная клавиша), `h: 2` — клавиша на два ряда
// (numpad +/Enter). Итог раскладки — 104 клавиши.
import type { ApmKeyProfile } from "./types";

export interface KeyDef {
  code: string;
  label: string;
  /** Ширина в юнитах (по умолчанию 1). */
  w?: number;
  /** Высота в юнитах (по умолчанию 1). */
  h?: number;
}

export interface GapDef {
  gap: number;
}

export type RowItem = KeyDef | GapDef;

export const isKey = (item: RowItem): item is KeyDef => "code" in item;

const k = (code: string, label: string, w?: number, h?: number): KeyDef => ({
  code,
  label,
  ...(w ? { w } : {}),
  ...(h ? { h } : {}),
});
const g = (gap: number): GapDef => ({ gap });

export const KEY_ROWS: RowItem[][] = [
  // Esc | F1–F4 | F5–F8 | F9–F12 | PrtSc ScrLk Pause
  [
    k("Escape", "Esc"), g(0.5),
    k("F1", "F1"), k("F2", "F2"), k("F3", "F3"), k("F4", "F4"), g(0.25),
    k("F5", "F5"), k("F6", "F6"), k("F7", "F7"), k("F8", "F8"), g(0.25),
    k("F9", "F9"), k("F10", "F10"), k("F11", "F11"), k("F12", "F12"), g(1.5),
    k("PrintScreen", "PrtSc"), k("ScrollLock", "ScrLk"), k("Pause", "Pause"),
  ],
  // ` 1–0 - = Backspace | Ins Home PgUp | NumLock / * -
  [
    k("Backquote", "`"), k("Digit1", "1"), k("Digit2", "2"), k("Digit3", "3"),
    k("Digit4", "4"), k("Digit5", "5"), k("Digit6", "6"), k("Digit7", "7"),
    k("Digit8", "8"), k("Digit9", "9"), k("Digit0", "0"), k("Minus", "-"),
    k("Equal", "="), k("Backspace", "Backspace", 2), g(0.5),
    k("Insert", "Ins"), k("Home", "Home"), k("PageUp", "PgUp"), g(0.5),
    k("NumLock", "NumLock"), k("NumpadDivide", "/"), k("NumpadMultiply", "*"),
    k("NumpadSubtract", "-"),
  ],
  // Tab Q–P [ ] \ | Del End PgDn | 7 8 9 +(2 ряда)
  [
    k("Tab", "Tab", 1.5), k("KeyQ", "Q"), k("KeyW", "W"), k("KeyE", "E"),
    k("KeyR", "R"), k("KeyT", "T"), k("KeyY", "Y"), k("KeyU", "U"),
    k("KeyI", "I"), k("KeyO", "O"), k("KeyP", "P"), k("BracketLeft", "["),
    k("BracketRight", "]"), k("Backslash", "\\", 1.5), g(0.5),
    k("Delete", "Del"), k("End", "End"), k("PageDown", "PgDn"), g(0.5),
    k("Numpad7", "7"), k("Numpad8", "8"), k("Numpad9", "9"),
    k("NumpadAdd", "+", 1, 2),
  ],
  // Caps A–L ; ' Enter | (nav пуст) | 4 5 6
  [
    k("CapsLock", "Caps", 1.75), k("KeyA", "A"), k("KeyS", "S"), k("KeyD", "D"),
    k("KeyF", "F"), k("KeyG", "G"), k("KeyH", "H"), k("KeyJ", "J"),
    k("KeyK", "K"), k("KeyL", "L"), k("Semicolon", ";"), k("Quote", "'"),
    k("Enter", "Enter", 2.25), g(4),
    k("Numpad4", "4"), k("Numpad5", "5"), k("Numpad6", "6"),
  ],
  // Shift Z–M , . / Shift | ↑ | 1 2 3 Enter(2 ряда)
  [
    k("ShiftLeft", "Shift", 2.25), k("KeyZ", "Z"), k("KeyX", "X"), k("KeyC", "C"),
    k("KeyV", "V"), k("KeyB", "B"), k("KeyN", "N"), k("KeyM", "M"),
    k("Comma", ","), k("Period", "."), k("Slash", "/"),
    k("ShiftRight", "Shift", 2.75), g(1.5),
    k("ArrowUp", "↑"), g(1.5),
    k("Numpad1", "1"), k("Numpad2", "2"), k("Numpad3", "3"),
    k("NumpadEnter", "Enter", 1, 2),
  ],
  // Ctrl Win Alt Space Alt Win Menu Ctrl | ← ↓ → | 0(2) .
  [
    k("ControlLeft", "Ctrl", 1.25), k("MetaLeft", "Win", 1.25),
    k("AltLeft", "Alt", 1.25), k("Space", "Space", 6.25),
    k("AltRight", "Alt", 1.25), k("MetaRight", "Win", 1.25),
    k("ContextMenu", "Menu", 1.25), k("ControlRight", "Ctrl", 1.25), g(0.5),
    k("ArrowLeft", "←"), k("ArrowDown", "↓"), k("ArrowRight", "→"), g(0.5),
    k("Numpad0", "0", 2), k("NumpadDecimal", "."),
  ],
];

/// Готовые наборы клавиш профилей — зеркало st-core (docs/schema.md → «APM»).
export const APM_PRESETS: Record<Exclude<ApmKeyProfile, "custom">, string[]> = {
  fps: [
    "KeyW", "KeyA", "KeyS", "KeyD", "ControlLeft", "ControlRight",
    "ShiftLeft", "ShiftRight", "Space", "Tab", "KeyE", "KeyF",
  ],
  moba: [
    "KeyQ", "KeyW", "KeyE", "KeyR", "KeyT", "KeyA", "KeyS", "KeyF", "KeyG",
    "AltLeft", "AltRight", "ControlLeft", "ControlRight", "Space", "Tab",
  ],
};

/** Все клавиши раскладки — код → подпись. */
export const ALL_KEYS: Map<string, string> = new Map(
  KEY_ROWS.flat().filter(isKey).map((key) => [key.code, key.label]),
);
