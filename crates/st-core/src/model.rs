mod chat;
mod clips;
mod config;
mod highlights;
mod timeline;
mod tracks;
pub use chat::*;
pub use clips::*;
pub use config::*;
pub use highlights::*;
pub use timeline::*;
pub use tracks::*;

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn de<T: serde::de::DeserializeOwned>(json: &str) -> T {
        serde_json::from_str(json).unwrap()
    }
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
        let m_new = Marker::new(3.0, "c");
        let known: std::collections::HashSet<Uuid> =
            [m_seen.id, m_deleted.id].into_iter().collect();
        let mut editor = Timeline::new(source.clone());
        let mut edited = m_seen.clone();
        edited.t = 100.0;
        editor.upsert_marker(edited);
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
        assert_eq!(merged.markers[0].t, 3.0);
        assert_eq!(merged.markers[1].t, 100.0);
    }
    #[test]
    fn merge_keeps_tracker_apm_samples() {
        let source = SourceInfo {
            kind: SourceKind::Recording,
            video_file: None,
            stream_started_at: None,
            recording_started_at: None,
        };
        let mut editor = Timeline::new(source.clone());
        editor.upsert_apm(ApmSample { t: 10.0, n: 2 });
        editor.upsert_apm(ApmSample { t: 30.0, n: 7 });
        let mut disk = Timeline::new(source);
        disk.upsert_apm(ApmSample { t: 10.0, n: 5 });
        disk.upsert_apm(ApmSample { t: 20.0, n: 1 });
        let merged = merge_timeline_on_save(&editor, Some(disk), &std::collections::HashSet::new());
        assert_eq!(
            merged.apm,
            vec![
                ApmSample { t: 10.0, n: 5 },
                ApmSample { t: 20.0, n: 1 },
                ApmSample { t: 30.0, n: 7 },
            ]
        );
    }
    #[test]
    fn upsert_apm_replaces_by_t_and_keeps_sorted() {
        let mut tl = Timeline::new(SourceInfo {
            kind: SourceKind::Stream,
            video_file: None,
            stream_started_at: None,
            recording_started_at: None,
        });
        tl.upsert_apm(ApmSample { t: 2.0, n: 1 });
        tl.upsert_apm(ApmSample { t: 1.0, n: 3 });
        tl.upsert_apm(ApmSample { t: 2.0, n: 9 });
        assert_eq!(
            tl.apm,
            vec![ApmSample { t: 1.0, n: 3 }, ApmSample { t: 2.0, n: 9 }]
        );
    }
    #[test]
    fn merge_keeps_tracker_mic_samples() {
        let source = SourceInfo {
            kind: SourceKind::Recording,
            video_file: None,
            stream_started_at: None,
            recording_started_at: None,
        };
        let mut editor = Timeline::new(source.clone());
        editor.upsert_mic(MicSample { t: 10.0, l: 0.3 });
        editor.upsert_mic(MicSample { t: 30.0, l: 0.9 });
        let mut disk = Timeline::new(source);
        disk.upsert_mic(MicSample { t: 10.0, l: 0.5 });
        disk.upsert_mic(MicSample { t: 20.0, l: 0.1 });
        let merged = merge_timeline_on_save(&editor, Some(disk), &std::collections::HashSet::new());
        assert_eq!(merged.mic.len(), 3);
        assert_eq!(merged.mic[0].t, 10.0);
        assert_eq!(merged.mic[0].l, 0.5);
        assert_eq!(merged.mic[1].t, 20.0);
        assert_eq!(merged.mic[2].t, 30.0);
        assert_eq!(merged.mic[2].l, 0.9);
    }
    #[test]
    fn upsert_mic_replaces_by_t_and_keeps_sorted() {
        let mut tl = Timeline::new(SourceInfo {
            kind: SourceKind::Stream,
            video_file: None,
            stream_started_at: None,
            recording_started_at: None,
        });
        tl.upsert_mic(MicSample { t: 2.0, l: 0.2 });
        tl.upsert_mic(MicSample { t: 1.0, l: 0.7 });
        tl.upsert_mic(MicSample { t: 2.0, l: 0.8 });
        assert_eq!(tl.mic.len(), 2);
        assert_eq!(tl.mic[0].t, 1.0);
        assert_eq!(tl.mic[1].l, 0.8);
    }
    #[test]
    fn timeline_serde_matches_schema_doc() {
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
          ],
          "apm": [
            { "t": 123.0, "n": 4 },
            { "t": 124.0, "n": 11 }
          ],
          "mic": [
            { "t": 123.0, "l": 0.21 },
            { "t": 124.0, "l": 0.64 }
          ]
        }"#;
        let tl: Timeline = de(json);
        assert_eq!(tl.version, 1);
        assert_eq!(tl.source.kind, SourceKind::Recording);
        assert_eq!(tl.markers[0].t, 123.456);
        assert_eq!(tl.markers[0].flag, "kill");
        assert_eq!(
            tl.apm,
            vec![ApmSample { t: 123.0, n: 4 }, ApmSample { t: 124.0, n: 11 }]
        );
        assert_eq!(
            tl.mic,
            vec![
                MicSample { t: 123.0, l: 0.21 },
                MicSample { t: 124.0, l: 0.64 }
            ]
        );
        let back: Timeline = de(&serde_json::to_string(&tl).unwrap());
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
        let cf: ClipsFile = de(json);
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
        let tl: Timeline = de(json);
        assert_eq!(tl.source.kind, SourceKind::Stream);
        assert!(tl.source.video_file.is_none());
    }
    #[test]
    fn default_flag_set_is_valid() {
        let set = FlagSetFile::default_set();
        set.validate().unwrap();
        assert_eq!(set.version, FLAG_SET_VERSION);
        let ids: std::collections::HashSet<_> = set.flags.iter().map(|f| f.id.as_str()).collect();
        for expected in ["mark", "highlight", "funny", "fail"] {
            assert!(ids.contains(expected), "missing default flag: {expected}");
        }
    }
    #[test]
    fn flag_set_file_serde_roundtrip() {
        let json = r#"{
          "version": 1,
          "flags": [
            { "id": "kill", "name": "Kill", "emoji": "💀", "hotkey": "Ctrl+Alt+1" },
            { "id": "funny", "name": "Funny", "emoji": "😂", "hotkey": "" }
          ]
        }"#;
        let set: FlagSetFile = de(json);
        set.validate().unwrap();
        let s = serde_json::to_string_pretty(&set).unwrap();
        let back: FlagSetFile = de(&s);
        assert_eq!(set, back);
    }
    #[test]
    fn flag_set_file_rejects_invalid_entries() {
        let missing_flags: Result<FlagSetFile, _> = serde_json::from_str(r#"{ "version": 1 }"#);
        assert!(missing_flags.is_err());
        let bad_id: FlagSetFile = serde_json::from_str(
            r#"{ "version": 1, "flags": [ { "id": "Bad Id", "name": "X", "emoji": "⭐", "hotkey": "" } ] }"#,
        )
        .unwrap();
        assert!(bad_id.validate().is_err());
        let dup_ids: FlagSetFile = serde_json::from_str(
            r#"{ "version": 1, "flags": [
              { "id": "x", "name": "X", "emoji": "⭐", "hotkey": "Ctrl+Alt+1" },
              { "id": "x", "name": "Y", "emoji": "🔥", "hotkey": "Ctrl+Alt+2" }
            ] }"#,
        )
        .unwrap();
        assert!(dup_ids.validate().is_err());
        let dup_hotkeys: FlagSetFile = serde_json::from_str(
            r#"{ "version": 1, "flags": [
              { "id": "x", "name": "X", "emoji": "⭐", "hotkey": "Ctrl+Alt+1" },
              { "id": "y", "name": "Y", "emoji": "🔥", "hotkey": "ctrl+alt+1" }
            ] }"#,
        )
        .unwrap();
        assert!(dup_hotkeys.validate().is_err());
    }
    #[test]
    fn transcript_file_roundtrip_and_merge() {
        let mut tf = TranscriptFile::new("en".into());
        tf.push_chunk(
            0.0,
            vec![TranscriptSegment {
                start: 1.0,
                end: 2.0,
                text: " hi ".into(),
            }],
        );
        tf.push_chunk(
            600.0,
            vec![
                TranscriptSegment {
                    start: 5.0,
                    end: 6.0,
                    text: "b".into(),
                },
                TranscriptSegment {
                    start: 0.5,
                    end: 1.0,
                    text: "  ".into(),
                },
            ],
        );
        tf.finish();
        assert!(tf.finished);
        assert_eq!(tf.segments.len(), 2);
        assert_eq!(tf.segments[0].text, "hi");
        assert_eq!(tf.segments[0].start, 1.0);
        assert_eq!(tf.segments[1].start, 605.0);
        assert_eq!(tf.segments[1].end, 606.0);
        let json = serde_json::to_string_pretty(&tf).unwrap();
        let back: TranscriptFile = de(&json);
        assert_eq!(back, tf);
    }

    #[test]
    fn export_config_subtitles_serde_defaults() {
        let old =
            r#"{"dir":"/clips","codec":"h264","quality":80,"container":"mp4","fast_copy":true}"#;
        let cfg: ExportConfig = de(old);
        assert_eq!(cfg.quality, 80);
        assert!(!cfg.subtitles.enabled);
        assert_eq!(cfg.subtitles.size, 5);
        assert_eq!(cfg.subtitles.position, SubtitlePosition::Bottom);
        let new = r#"{"dir":"","codec":"h265","quality":50,"container":"mkv","fast_copy":false,"subtitles":{"enabled":true,"size":12,"position":"top"}}"#;
        let cfg: ExportConfig = de(new);
        assert!(cfg.subtitles.enabled);
        assert_eq!(cfg.subtitles.size, 12);
        assert_eq!(cfg.subtitles.position, SubtitlePosition::Top);
        let json = serde_json::to_string(&cfg).unwrap();
        let back: ExportConfig = de(&json);
        assert_eq!(back, cfg);
        let partial = r#"{"dir":"","codec":"h264","quality":10,"container":"mp4","fast_copy":false,"subtitles":{"enabled":true}}"#;
        let cfg: ExportConfig = de(partial);
        assert_eq!(cfg.subtitles.size, 5);
        assert_eq!(cfg.subtitles.position, SubtitlePosition::Bottom);
    }

    #[test]
    fn subtitle_size_clamps() {
        let mut s = SubtitleConfig {
            size: 1,
            ..Default::default()
        };
        assert_eq!(s.clamped_size(), SubtitleConfig::MIN_SIZE);
        s.size = 200;
        assert_eq!(s.clamped_size(), SubtitleConfig::MAX_SIZE);
        s.size = 7;
        assert_eq!(s.clamped_size(), 7);
    }

    #[test]
    fn tracks_validate_locks_primary() {
        let mut tf = TracksFile::primary("v.mkv", "v.mkv");
        let pid = tf.tracks[0].id;
        assert!(tf.validate(Some(pid)).is_ok());
        tf.tracks[0].muted = true;
        assert!(tf.validate(Some(pid)).is_err());
        tf.tracks[0].muted = false;
        tf.tracks
            .push(Track::new("music", TrackKind::Audio, "m.mp3"));
        assert!(tf.validate(Some(pid)).is_ok());
        let dup = tf.tracks[1].clone();
        tf.tracks.push(dup);
        assert!(tf.validate(Some(pid)).is_err());
        tf.tracks.remove(2);
        tf.tracks.remove(0);
        assert!(tf.validate(Some(pid)).is_err());
        let replaced = TracksFile::primary("v.mkv", "v.mkv");
        assert!(replaced.validate(Some(Uuid::new_v4())).is_err());
        let mut not_video = TracksFile::primary("v.mkv", "v.mkv");
        not_video.tracks[0].kind = TrackKind::Audio;
        assert!(not_video.validate(None).is_err());
    }
    #[test]
    fn track_crop_serde_defaults() {
        let old = r#"{"id":"0b0f4a6e-8c4c-4f2a-9d5e-1f6a7b8c9d0e","name":"cam","kind":"video","file":"cam.mp4","muted":false}"#;
        let track: Track = de(old);
        assert_eq!(track.crop, None);
        let new = r#"{"id":"0b0f4a6e-8c4c-4f2a-9d5e-1f6a7b8c9d0e","name":"cam","kind":"video","file":"cam.mp4","muted":true,"crop":{"x":1,"y":2,"w":3,"h":4}}"#;
        let track: Track = de(new);
        assert_eq!(
            track.crop,
            Some(Crop {
                x: 1,
                y: 2,
                w: 3,
                h: 4
            })
        );
    }
    #[test]
    fn loudness_file_freshness() {
        let tmp = tempfile::tempdir().unwrap();
        let media = tmp.path().join("m.mp3");
        std::fs::write(&media, b"abc").unwrap();
        let meta = std::fs::metadata(&media).unwrap();
        let mtime = meta
            .modified()
            .unwrap()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        let file = LoudnessFile::new(vec![MicSample { t: 0.0, l: 0.5 }], meta.len(), mtime);
        assert!(file.is_fresh(&media));
        std::fs::write(&media, b"abcd").unwrap();
        assert!(!file.is_fresh(&media));
        assert!(!file.is_fresh(&tmp.path().join("missing.mp3")));
    }

    #[test]
    fn timeline_audio_source_serde_defaults() {
        let old = r##"{"style":"bars","opacity":80,"color_flags":"#f59e0b","color_apm":"#38bdf8","color_mic":"#fb923c","color_dyn":"#a78bfa"}"##;
        let cfg: TimelineConfig = de(old);
        assert_eq!(cfg.audio_source, AudioSource::Microphone);
        let new = r##"{"style":"curve","audio_source":"video","opacity":50,"color_flags":"#a","color_apm":"#b","color_mic":"#c","color_dyn":"#d"}"##;
        let cfg: TimelineConfig = de(new);
        assert_eq!(cfg.audio_source, AudioSource::Video);
        let json = serde_json::to_string(&cfg).unwrap();
        let back: TimelineConfig = de(&json);
        assert_eq!(back, cfg);
    }
    #[test]
    fn track_items_serde_defaults_and_validate() {
        let old = r#"{"id":"4b2b46b8-1c60-4b01-9a15-9c5319b2ac13","name":"v","kind":"video","file":"a.mp4","muted":false,"crop":null}"#;
        let track: Track = de(old);
        assert!(track.items.is_empty());
        let json = r#"{"kind":"image","source":"assets/logo.png","start":1.0,"end":3.0}"#;
        let item: TrackItem = de(json);
        assert_eq!(item.kind, ItemKind::Image);
        assert!((item.w - 0.3).abs() < f64::EPSILON);
        assert!((item.opacity - 1.0).abs() < f64::EPSILON);
        assert_eq!(item.color, "#ffffff");
        assert!((item.volume - 1.0).abs() < f32::EPSILON);
        item.validate().unwrap();
        let bad = TrackItem {
            end: 1.0,
            ..item.clone()
        };
        assert!(bad.validate().is_err());
        let empty_text = TrackItem {
            kind: ItemKind::Text,
            source: String::new(),
            text: " ".into(),
            ..item.clone()
        };
        assert!(empty_text.validate().is_err());
        let loud = TrackItem {
            volume: 3.0,
            ..item.clone()
        };
        assert!(loud.validate().unwrap_err().contains("volume"));
        let sound = TrackItem::new(ItemKind::Audio, "assets/sfx.mp3", "", 1.0, 3.0);
        sound.validate().unwrap();
        let empty_source = TrackItem {
            source: String::new(),
            ..sound.clone()
        };
        assert!(empty_source.validate().is_err());
        let file: TracksFile = serde_json::from_str(
            r#"{"version":1,"tracks":[{"id":"11111111-1111-1111-1111-111111111111","name":"v","kind":"video","file":"v.mp4","muted":false,"crop":null}]}"#,
        )
        .unwrap();
        let mut with_audio = file.clone();
        with_audio
            .tracks
            .push(Track::new("a", TrackKind::Audio, "a.mp3"));
        with_audio.tracks[1].items.push(item.clone());
        assert!(with_audio.validate(None).unwrap_err().contains("video"));
        with_audio.tracks[1].items = vec![sound.clone()];
        with_audio.validate(None).unwrap();
        let mut sound_on_video = file;
        sound_on_video.tracks[0].items.push(sound);
        assert!(sound_on_video.validate(None).unwrap_err().contains("audio"));
    }
    #[test]
    fn clip_audio_serde_defaults() {
        let old = r#"{"id":"4b2b46b8-1c60-4b01-9a15-9c5319b2ac13","name":"kill","in":120.0,"out":127.5,"flag":null,"enabled":true}"#;
        let clip: Clip = de(old);
        assert!(clip.audio.is_default());
        let mut clip = Clip::new("c", 0.0, 5.0);
        clip.audio = ClipAudio {
            volume: 0.5,
            mute: false,
            replace: Some("/m/take2.wav".into()),
            duck: Some(ClipDuck {
                level: 0.1,
                window: 2.0,
            }),
        };
        assert!(!clip.audio.is_default());
        let json = serde_json::to_string(&clip).unwrap();
        let back: Clip = de(&json);
        assert_eq!(back.audio, clip.audio);
        assert_eq!(back.audio.duck.as_ref().unwrap().window, 2.0);
    }
    #[test]
    fn export_watermark_serde_defaults() {
        let old = r#"{"dir":"","codec":"h264","quality":100,"container":"mp4","fast_copy":false}"#;
        let cfg: ExportConfig = de(old);
        assert!(!cfg.watermark.enabled);
        assert!((cfg.watermark.x - 0.8).abs() < f64::EPSILON);
        assert!((cfg.watermark.scale - 0.15).abs() < f64::EPSILON);
        let wm = WatermarkConfig {
            enabled: true,
            image: "/img/logo.png".into(),
            x: 0.1,
            y: 0.2,
            scale: 0.3,
            opacity: 0.4,
        };
        let full = ExportConfig {
            watermark: wm,
            ..ExportConfig::default()
        };
        let json = serde_json::to_string(&full).unwrap();
        let back: ExportConfig = de(&json);
        assert_eq!(back.watermark, full.watermark);
    }
    #[test]
    fn export_presets_serde_defaults() {
        let old = r#"{"dir":"","codec":"h264","quality":100,"container":"mp4","fast_copy":false}"#;
        let cfg: ExportConfig = de(old);
        assert!(cfg.presets.is_empty());
        let preset = ExportPreset {
            id: Uuid::new_v4(),
            name: "web".into(),
            codec: Codec::H265,
            quality: 80,
            container: Container::Mkv,
            fast_copy: true,
            subtitles: SubtitleConfig::default(),
            default: true,
        };
        let full = ExportConfig {
            presets: vec![preset],
            ..ExportConfig::default()
        };
        let json = serde_json::to_string(&full).unwrap();
        let back: ExportConfig = de(&json);
        assert_eq!(back.presets, full.presets);
        assert!(back.presets[0].default);
    }
    #[test]
    fn chat_config_serde_defaults() {
        let back: ChatConfig = de("{}");
        assert!(!back.enabled);
        assert_eq!(back.platform, ChatPlatform::Twitch);
        assert!(back.channel.is_empty());
        assert!((back.w - 0.22).abs() < f64::EPSILON);
        assert!((back.opacity - 1.0).abs() < f64::EPSILON);
        let cfg = ChatConfig {
            enabled: true,
            platform: ChatPlatform::Youtube,
            channel: "video-id".into(),
            x: 0.5,
            y: 0.1,
            w: 0.3,
            h: 0.4,
            opacity: 0.8,
        };
        let json = serde_json::to_string(&cfg).unwrap();
        assert_eq!(serde_json::from_str::<ChatConfig>(&json).unwrap(), cfg);
    }
    #[test]
    fn transcript_file_progress_fields_default() {
        let mut tf = TranscriptFile::new("en".into());
        assert!(!tf.finished);
        assert_eq!(tf.transcribed_secs, 0.0);
        tf.transcribed_secs = 600.0;
        let json = serde_json::to_string_pretty(&tf).unwrap();
        let back: TranscriptFile = de(&json);
        assert_eq!(back.transcribed_secs, 600.0);
        let old: TranscriptFile = de(r#"{ "version": 1, "segments": [] }"#);
        assert!(!old.finished);
        assert_eq!(old.transcribed_secs, 0.0);
    }

    #[test]
    fn config_serde_roundtrip() {
        let cfg = Config::default();
        assert!(cfg.dynamic.auto);
        assert!(cfg.deps.ffmpeg_prompt);
        let s = serde_json::to_string_pretty(&cfg).unwrap();
        let back: Config = de(&s);
        assert_eq!(cfg, back);
        assert_eq!(cfg.flag("mark").unwrap().hotkey, "Ctrl+Alt+1");
    }
    #[test]
    fn config_without_data_gets_defaults() {
        let mut json = serde_json::to_value(Config::default()).unwrap();
        let obj = json.as_object_mut().unwrap();
        obj.remove("data");
        let cfg: Config = serde_json::from_value(json).unwrap();
        assert_eq!(cfg.data, DataConfig::default());
        assert!(cfg.data.same_as_records);
        assert!(cfg.data.dir.is_empty());
    }

    #[test]
    fn config_without_stt_gets_defaults() {
        let mut json = serde_json::to_value(Config::default()).unwrap();
        let obj = json.as_object_mut().unwrap();
        obj.remove("stt");
        let cfg: Config = serde_json::from_value(json).unwrap();
        assert_eq!(cfg.stt, SttConfig::default());
        assert_eq!(cfg.stt.engine, SttEngine::None);
        assert_eq!(cfg.stt.model, "base");
    }

    #[test]
    fn stt_config_serde_roundtrip() {
        let cfg = Config {
            stt: SttConfig {
                engine: SttEngine::Local,
                model: "small.en".into(),
                language: "ru".into(),
                pause_secs: 2.5,
            },
            ..Config::default()
        };
        let json = serde_json::to_string(&cfg).unwrap();
        assert!(json.contains("\"engine\":\"local\""));
        let back: Config = de(&json);
        assert_eq!(back, cfg);
    }

    #[test]
    fn config_without_ai_gets_defaults() {
        let json = serde_json::json!({
            "version": 1,
            "obs": {"host": "localhost", "port": 4455, "password": "x"},
            "flags": [],
            "export": {"dir": "", "codec": "h264", "quality": 100, "container": "mp4", "fast_copy": false}
        });
        let cfg: Config = serde_json::from_value(json).unwrap();
        assert_eq!(cfg.ai, AiConfig::default());
        assert_eq!(cfg.ai.provider, AiProvider::None);
        assert_eq!(
            serde_json::to_value(&cfg).unwrap()["ai"]["provider"],
            "none"
        );
    }
    #[test]
    fn config_without_apm_gets_defaults() {
        let json = r#"{
          "version": 1,
          "obs": { "host": "localhost", "port": 4455, "password": "" },
          "flags": [],
          "export": { "dir": "", "codec": "h264", "quality": 100, "container": "mp4", "fast_copy": false }
        }"#;
        let cfg: Config = de(json);
        assert_eq!(cfg.apm, ApmConfig::default());
        assert!(cfg.apm.keyboard && cfg.apm.mouse);
        assert_eq!(cfg.apm.excluded_apps, vec!["Telegram", "Discord"]);
        assert_eq!(cfg.apm.key_profile, ApmKeyProfile::Fps);
        assert!(cfg.apm.keys.contains(&"KeyW".to_string()));
    }
    #[test]
    fn apm_presets_match_profiles() {
        assert_eq!(ApmKeyProfile::Fps.keys().unwrap(), APM_PRESET_FPS);
        assert_eq!(ApmKeyProfile::Moba.keys().unwrap(), APM_PRESET_MOBA);
        assert!(ApmKeyProfile::Custom.keys().is_none());
    }
    #[test]
    fn update_config_defaults_and_roundtrip() {
        let json = r#"{
          "version": 1,
          "obs": { "host": "localhost", "port": 4455, "password": "" },
          "flags": [],
          "export": { "dir": "", "codec": "h264", "quality": 100, "container": "mp4", "fast_copy": false }
        }"#;
        let cfg: Config = de(json);
        assert_eq!(cfg.update, UpdateConfig::default());
        assert_eq!(cfg.update.channel, UpdateChannel::Release);
        let mut cfg = cfg;
        cfg.update.channel = UpdateChannel::Beta;
        let text = serde_json::to_string(&cfg).unwrap();
        let back: Config = de(&text);
        assert_eq!(back.update.channel, UpdateChannel::Beta);
    }
    #[test]
    fn update_channel_parses_lowercase() {
        assert_eq!(
            serde_json::from_str::<UpdateChannel>(r#""beta""#).unwrap(),
            UpdateChannel::Beta
        );
        assert_eq!(
            serde_json::from_str::<UpdateChannel>(r#""release""#).unwrap(),
            UpdateChannel::Release
        );
        assert!(serde_json::from_str::<UpdateChannel>(r#""gamma""#).is_err());
    }
}
