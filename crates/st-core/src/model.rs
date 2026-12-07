//! Модели данных stream-tracker.
//!
//! Источник истины по форматам — `docs/schema.md`. Любое изменение полей или их
//! семантики сначала фиксируется там (см. правило актуализации доков).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Текущая версия всех JSON-схем проекта.
pub const SCHEMA_VERSION: u32 = 1;

// ---------------------------------------------------------------------------
// config.json
// ---------------------------------------------------------------------------

/// Подключение к obs-websocket v5.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObsConfig {
    pub host: String,
    pub port: u16,
    pub password: String,
}

impl Default for ObsConfig {
    fn default() -> Self {
        Self {
            host: "localhost".into(),
            port: 4455,
            password: String::new(),
        }
    }
}

/// Определение флага: хоткей + эмодзи + имя.
///
/// Маркеры ссылаются на `id` (стабильный), а не на `name` — переименование
/// флага не ломает старые данные.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlagDef {
    pub id: String,
    pub name: String,
    pub emoji: String,
    /// Комбинация вида `Ctrl+Alt+1`; пусто — хоткей не назначен.
    pub hotkey: String,
}

/// Кодек экспорта.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Codec {
    #[default]
    H264,
    H265,
}

/// Контейнер выходного файла.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Container {
    #[default]
    Mp4,
    Mkv,
}

/// Настройки экспорта клипов.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExportConfig {
    /// Каталог экспорта; пусто = `<каталог видео>/clips`.
    pub dir: String,
    pub codec: Codec,
    /// CRF ре-энкода (меньше = лучше качество).
    pub crf: u8,
    pub container: Container,
    /// Stream copy: быстро, но граница клипа сдвигается до ключевого кадра.
    pub fast_copy: bool,
}

impl Default for ExportConfig {
    fn default() -> Self {
        Self {
            dir: String::new(),
            codec: Codec::default(),
            crf: 18,
            container: Container::default(),
            fast_copy: false,
        }
    }
}

/// `config.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Config {
    pub version: u32,
    pub obs: ObsConfig,
    pub flags: Vec<FlagDef>,
    pub export: ExportConfig,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: SCHEMA_VERSION,
            obs: ObsConfig::default(),
            flags: vec![FlagDef {
                id: "mark".into(),
                name: "Метка".into(),
                emoji: "🚩".into(),
                hotkey: "Ctrl+Alt+M".into(),
            }],
            export: ExportConfig::default(),
        }
    }
}

impl Config {
    /// Ищет флаг по id.
    pub fn flag(&self, id: &str) -> Option<&FlagDef> {
        self.flags.iter().find(|f| f.id == id)
    }
}

// ---------------------------------------------------------------------------
// <stem>.json — таймлайн
// ---------------------------------------------------------------------------

/// Источник таймлайна.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SourceKind {
    /// Запись видео — таймкоды от старта активного времени записи.
    Recording,
    /// Стрим без записи — таймкоды от старта стрима.
    Stream,
}

/// `source` таймлайна.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceInfo {
    pub kind: SourceKind,
    /// Имя видеофайла; null для стрима без записи.
    #[serde(default)]
    pub video_file: Option<String>,
    #[serde(default)]
    pub stream_started_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub recording_started_at: Option<DateTime<Utc>>,
}

/// Маркер-флаг на таймлайне.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Marker {
    pub id: Uuid,
    /// Таймкод, сек от начала активного времени (паузы исключены).
    pub t: f64,
    /// **id** флага из `config.json` (не имя).
    pub flag: String,
    #[serde(default)]
    pub note: String,
    pub updated: DateTime<Utc>,
}

impl Marker {
    pub fn new(t: f64, flag: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            t,
            flag: flag.into(),
            note: String::new(),
            updated: Utc::now(),
        }
    }
}

/// `<stem>.json` — таймлайн сессии.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Timeline {
    pub version: u32,
    pub created: DateTime<Utc>,
    pub source: SourceInfo,
    pub markers: Vec<Marker>,
}

impl Timeline {
    pub fn new(source: SourceInfo) -> Self {
        Self {
            version: SCHEMA_VERSION,
            created: Utc::now(),
            source,
            markers: Vec::new(),
        }
    }

    /// Добавляет маркер, сохраняя сортировку по `t`.
    pub fn add_marker(&mut self, marker: Marker) {
        let pos = self
            .markers
            .iter()
            .position(|m| m.t > marker.t)
            .unwrap_or(self.markers.len());
        self.markers.insert(pos, marker);
    }

    /// Вставляет или обновляет маркер по `id`, сохраняя сортировку по `t`.
    pub fn upsert_marker(&mut self, marker: Marker) {
        self.markers.retain(|m| m.id != marker.id);
        self.add_marker(marker);
    }

    /// Удаляет маркер по `id`. Возвращает `true`, если маркер был.
    pub fn remove_marker(&mut self, id: Uuid) -> bool {
        let before = self.markers.len();
        self.markers.retain(|m| m.id != id);
        self.markers.len() != before
    }

    /// Сортирует маркеры по `t` (стабильно, одинаковые `t` не переставляет).
    pub fn sort_markers(&mut self) {
        self.markers.sort_by(|a, b| a.t.total_cmp(&b.t));
    }
}

/// Слияние при сохранении из редактора: см. docs/behavior.md → «Конфликт правок».
///
/// * `editor` — состояние редактора (авторитетно для правок и удалений);
/// * `disk` — то, что сейчас лежит на диске (пишет и трекер);
/// * `known_ids` — id маркеров, которые редактор видел на момент загрузки.
///
/// Маркеры с диска, которых редактор не видел (`known_ids`), — добавленные трекером
/// после загрузки: они сохраняются. Всё остальное берётся из `editor`.
pub fn merge_timeline_on_save(
    editor: &Timeline,
    disk: Option<Timeline>,
    known_ids: &std::collections::HashSet<Uuid>,
) -> Timeline {
    let mut merged = editor.clone();
    if let Some(disk) = disk {
        for m in disk.markers {
            if !known_ids.contains(&m.id) && !merged.markers.iter().any(|e| e.id == m.id) {
                merged.markers.push(m);
            }
        }
        merged.sort_markers();
    }
    merged
}

// ---------------------------------------------------------------------------
// <stem>.clips.json — очередь клипов
// ---------------------------------------------------------------------------

/// Прямоугольник кропа в пикселях исходника.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Crop {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

/// Клип в очереди на рендер.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub id: Uuid,
    pub name: String,
    /// Начало клипа, сек.
    #[serde(rename = "in")]
    pub in_point: f64,
    /// Конец клипа, сек; `out > in`.
    #[serde(rename = "out")]
    pub out_point: f64,
    /// Кроп; null = весь кадр.
    #[serde(default)]
    pub crop: Option<Crop>,
    /// Опциональная привязка к флагу.
    #[serde(default)]
    pub flag: Option<String>,
    /// false = пропустить при рендере.
    #[serde(default = "default_true")]
    pub enabled: bool,
}

fn default_true() -> bool {
    true
}

impl Clip {
    pub fn new(name: impl Into<String>, in_point: f64, out_point: f64) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            in_point,
            out_point,
            crop: None,
            flag: None,
            enabled: true,
        }
    }

    pub fn duration(&self) -> f64 {
        self.out_point - self.in_point
    }
}

/// `<stem>.clips.json` — очередь клипов.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClipsFile {
    pub version: u32,
    pub clips: Vec<Clip>,
}

impl Default for ClipsFile {
    fn default() -> Self {
        Self {
            version: SCHEMA_VERSION,
            clips: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marker_insert_keeps_sorted_order() {
        let mut tl = Timeline::new(SourceInfo {
            kind: SourceKind::Recording,
            video_file: Some("v.mkv".into()),
            stream_started_at: None,
            recording_started_at: None,
        });
        tl.add_marker(Marker::new(10.0, "a"));
        tl.add_marker(Marker::new(30.0, "b"));
        tl.add_marker(Marker::new(20.0, "c"));
        let ts: Vec<f64> = tl.markers.iter().map(|m| m.t).collect();
        assert_eq!(ts, vec![10.0, 20.0, 30.0]);
    }

    #[test]
    fn upsert_moves_marker_on_t_change() {
        let mut tl = Timeline::new(SourceInfo {
            kind: SourceKind::Recording,
            video_file: None,
            stream_started_at: None,
            recording_started_at: None,
        });
        let mut m = Marker::new(5.0, "a");
        let id = m.id;
        tl.add_marker(m.clone());
        tl.add_marker(Marker::new(15.0, "b"));
        m.t = 25.0;
        tl.upsert_marker(m);
        assert_eq!(tl.markers.len(), 2);
        assert_eq!(tl.markers[1].id, id);
        assert_eq!(tl.markers[1].t, 25.0);
    }

    #[test]
    fn merge_keeps_tracker_additions_and_editor_edits() {
        let source = SourceInfo {
            kind: SourceKind::Recording,
            video_file: None,
            stream_started_at: None,
            recording_started_at: None,
        };
        let m_seen = Marker::new(1.0, "a");
        let m_deleted = Marker::new(2.0, "b");
        let m_new = Marker::new(3.0, "c"); // добавлен трекером после загрузки

        let known: std::collections::HashSet<Uuid> =
            [m_seen.id, m_deleted.id].into_iter().collect();

        let mut editor = Timeline::new(source.clone());
        let mut edited = m_seen.clone();
        edited.t = 100.0; // правка редактора
        editor.upsert_marker(edited);
        // m_deleted удалён редактором

        let mut disk = Timeline::new(source);
        disk.add_marker(m_seen.clone());
        disk.add_marker(m_deleted.clone());
        disk.add_marker(m_new.clone());

        let merged = merge_timeline_on_save(&editor, Some(disk), &known);
        let ids: Vec<Uuid> = merged.markers.iter().map(|m| m.id).collect();
        assert_eq!(ids.len(), 2);
        assert!(ids.contains(&m_seen.id));
        assert!(ids.contains(&m_new.id));
        assert!(!ids.contains(&m_deleted.id));
        assert_eq!(merged.markers[0].t, 3.0); // сортировка по t
        assert_eq!(merged.markers[1].t, 100.0);
    }

    #[test]
    fn timeline_serde_matches_schema_doc() {
        // Пример из docs/schema.md (поля in/out, даты RFC3339, version).
        let json = r#"{
          "version": 1,
          "created": "2025-06-11T20:30:00Z",
          "source": {
            "kind": "recording",
            "video_file": "2025-06-11_20-30-00.mkv",
            "stream_started_at": "2025-06-11T19:58:12Z",
            "recording_started_at": "2025-06-11T20:30:00Z"
          },
          "markers": [
            {
              "id": "0b6f8f2e-6c3a-4a2b-9d0e-1f2a3b4c5d6e",
              "t": 123.456,
              "flag": "kill",
              "note": "",
              "updated": "2025-06-11T20:32:05Z"
            }
          ]
        }"#;
        let tl: Timeline = serde_json::from_str(json).unwrap();
        assert_eq!(tl.version, 1);
        assert_eq!(tl.source.kind, SourceKind::Recording);
        assert_eq!(tl.markers[0].t, 123.456);
        assert_eq!(tl.markers[0].flag, "kill");
        // round-trip: повторная сериализация даёт валидный JSON с теми же данными
        let back: Timeline = serde_json::from_str(&serde_json::to_string(&tl).unwrap()).unwrap();
        assert_eq!(tl, back);
    }

    #[test]
    fn clips_serde_uses_in_out_keys() {
        let json = r#"{
          "version": 1,
          "clips": [
            {
              "id": "b2c1d4e5-1111-4222-8333-444455556666",
              "name": "kill_moment",
              "in": 120.0,
              "out": 127.5,
              "crop": { "x": 100, "y": 0, "w": 720, "h": 1280 },
              "flag": "kill",
              "enabled": true
            }
          ]
        }"#;
        let cf: ClipsFile = serde_json::from_str(json).unwrap();
        assert_eq!(cf.clips[0].in_point, 120.0);
        assert_eq!(cf.clips[0].out_point, 127.5);
        assert_eq!(cf.clips[0].crop.unwrap().w, 720);
        let s = serde_json::to_string(&cf).unwrap();
        assert!(s.contains("\"in\":120.0") || s.contains("\"in\":120"));
    }

    #[test]
    fn unknown_fields_are_tolerated() {
        let json = r#"{
          "version": 1,
          "created": "2025-06-11T20:30:00Z",
          "source": { "kind": "stream" },
          "markers": [],
          "future_field": true
        }"#;
        let tl: Timeline = serde_json::from_str(json).unwrap();
        assert_eq!(tl.source.kind, SourceKind::Stream);
        assert!(tl.source.video_file.is_none());
    }

    #[test]
    fn config_serde_roundtrip() {
        let cfg = Config::default();
        let s = serde_json::to_string_pretty(&cfg).unwrap();
        let back: Config = serde_json::from_str(&s).unwrap();
        assert_eq!(cfg, back);
        assert_eq!(cfg.flag("mark").unwrap().hotkey, "Ctrl+Alt+M");
    }
}
