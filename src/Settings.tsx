import { expectArray, reportError } from "./errors";
import { useEffect, useState } from "react";
import { api } from "./api";
import ModelPicker from "./ModelPicker";
import ApmSettings from "./ApmSettings";
import MicSettings from "./MicSettings";
import SttSettings from "./SttSettings";
import DynamicSettings from "./DynamicSettings";
import Tabs from "./Tabs";
import Modal from "./ui/Modal";
import ObsFields from "./ui/ObsFields";
import ChatFields from "./ui/ChatFields";
import { Button, Col, Field, HotkeyButton, IconButton, Label, Notice, Row, Section, Select, Switch, TextInput } from "./ui/kit";
import DepsPanel from "./DepsPanel";
import HelpPanel from "./HelpPanel";
import type { TFn } from "./i18n";
import type {
  AiConfig,
  AiModel,
  ApmConfig,
  AudioSource,
  CloseBehavior,
  HotkeysConfig,
  Config,
  FlagDef,
  Language,
  MicConfig,
  SttConfig,
  SubtitlePosition,
} from "./types";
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
type TabId =
  | "general"
  | "hotkeys"
  | "apm"
  | "voice"
  | "video"
  | "timeline"
  | "integration"
  | "deps"
  | "help";
interface Props {
  t: TFn;
  config: Config;
  initialTab?: string;
  onClose: () => void;
  onSaved: (saved: Config) => void;
  videoAudio: { processed: boolean; stale: boolean } | null;
  videoAudioBusy: boolean;
  onAnalyzeVideoAudio: () => void;
}
export default function Settings({
  t,
  config,
  initialTab,
  onClose,
  onSaved,
  videoAudio,
  videoAudioBusy,
  onAnalyzeVideoAudio,
}: Props) {
  const [draft, setDraft] = useState<Config>(() => JSON.parse(JSON.stringify(config)));
  const [tab, setTab] = useState<TabId>((initialTab as TabId) ?? "general");
  const [capturing, setCapturing] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [aiResult, setAiResult] = useState<string | null>(null);
  const [aiHint, setAiHint] = useState<string | null>(null);
  const [aiModels, setAiModels] = useState<AiModel[]>([]);
  const [lastSaved, setLastSaved] = useState(() => JSON.stringify(config));
  const dirty = JSON.stringify(draft) !== lastSaved;
  useEffect(() => {
    const root = document.documentElement;
    for (const [key, value] of Object.entries(draft.timeline)) {
      if (key.startsWith("color_")) root.style.setProperty(`--track-${key.slice(6)}`, value);
    }
  }, [draft.timeline]);
  const aiProvider = draft.ai.provider;
  const showAiKey = aiProvider === "openai" || aiProvider === "claude" || aiProvider === "openrouter" || aiProvider === "custom";
  const showAiBaseUrl = aiProvider === "ollama" || aiProvider === "custom";
  const loadAiModels = () => {
    setAiHint(null);
    api
      .aiModels(draft.ai)
      .then((models) => {
        const list = expectArray<AiModel>(models);
        setAiModels(list);
        setAiHint(t("settings.ai_models_loaded", String(list.length)));
      })
      .catch((e) => {
      reportError(e);
      setAiHint(String(e));
    });
  };
  const checkAi = () => {
    setAiResult(null);
    api
      .aiCheck(draft.ai)
      .then((m) => setAiResult(t("settings.ai_check_ok", m)))
      .catch((e) => {
      reportError(e);
      setAiResult(String(e));
    });
  };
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
      if (capturing.startsWith("hk:")) {
        const key = capturing.slice(3) as keyof HotkeysConfig;
        setDraft((d) => ({ ...d, hotkeys: { ...d.hotkeys, [key]: combo } }));
      } else {
        setDraft((d) => ({
          ...d,
          flags: d.flags.map((f) => (f.id === capturing ? { ...f, hotkey: combo } : f)),
        }));
      }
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
          name: t("settings.new_flag"),
          emoji: "⭐",
          hotkey: "",
        },
      ],
    }));
  const importFlags = async () => {
    await api
      .importFlags()
      .then((set) => {
        if (set) setDraft((d) => ({ ...d, flags: set.flags }));
      })
      .catch((e) => {
        setError(String(e));
        reportError(e);
      });
  };
  const exportFlags = async () => {
    await api.exportFlags(draft.flags).catch((e) => {
      setError(String(e));
      reportError(e);
    });
  };
  const save = async () => {
    const ids = new Set<string>();
    for (const f of draft.flags) {
      if (!/^[a-z0-9_-]+$/.test(f.id)) {
        setError(t("settings.err_bad_id", f.id));
        return;
      }
      if (ids.has(f.id)) {
        setError(t("settings.err_dup_id", f.id));
        return;
      }
      ids.add(f.id);
    }
    const hotkeys = [
      ...draft.flags.map((f) => f.hotkey.trim().toLowerCase()),
      ...Object.values(draft.hotkeys).map((h) => h.trim().toLowerCase()),
    ].filter(Boolean);
    if (new Set(hotkeys).size !== hotkeys.length) {
      setError(t("settings.err_hotkey_conflict"));
      return;
    }
    await api
      .saveConfig(draft)
      .then(() => {
        setLastSaved(JSON.stringify(draft));
        onSaved(draft);
      })
      .catch((e) => {
        setError(String(e));
        reportError(e);
      });
  };
  return (
    <Modal
      title={t("settings.title")}
      closeTitle={t("settings.close")}
      fill
      closeButton
      onClose={onClose}
    >
        <Tabs
          tabs={[
            { id: "general", label: t("settings.tab_general") },
            { id: "hotkeys", label: t("settings.tab_hotkeys") },
            { id: "apm", label: t("settings.tab_apm") },
            { id: "voice", label: t("settings.tab_voice") },
            { id: "video", label: t("settings.tab_video") },
            { id: "timeline", label: t("settings.tab_timeline") },
            { id: "integration", label: t("settings.tab_integration") },
            { id: "deps", label: t("deps.title") },
            { id: "help", label: t("help.title") },
          ]}
          active={tab}
          onSelect={(id) => setTab(id as typeof tab)}
        />
        <div className="modal-body">
        {tab === "general" && (
          <>
            <Section title={t("settings.window")}>
              <Field>
                <Label>{t("settings.close_behavior")}</Label>
                <Select value={draft.window.close_behavior} onChange={(e) =>
                    setDraft((d) => ({
                      ...d,
                      window: {
                        ...d.window,
                        close_behavior: e.target.value as CloseBehavior,
                      },
                    }))
                  }>
                  <option value="hide_to_tray">{t("settings.close_hide")}</option>
                  <option value="close">{t("settings.close_quit")}</option>
                </Select>
                <span className="dim">{t("settings.close_hint")}</span>
              </Field>
            </Section>
            <Section title={t("settings.language")}>
              <Field>
                <Select value={draft.ui.language} onChange={(e) =>
                    setDraft((d) => ({ ...d, ui: { ...d.ui, language: e.target.value as Language } }))
                  }>
                  <option value="en">English</option>
                  <option value="ru">Русский</option>
                </Select>
              </Field>
            </Section>
            <Section title={t("settings.profile")}>
              <Col>
                <Row>
                  <Button onClick={() => void api.exportProfile()}>
                    {t("settings.profile_export")}
                  </Button>
                  <Button onClick={() =>
                      void api.importProfile().then((cfg) => {
                        if (cfg) {
                          setDraft(cfg);
                          setLastSaved(JSON.stringify(cfg));
                          onSaved(cfg);
                        }
                      })
                    }>
                    {t("settings.profile_import")}
                  </Button>
                </Row>
                <span className="dim">{t("settings.profile_hint")}</span>
              </Col>
            </Section>
            <Section title={t("data.title")}>
              <Col>
                <Field>
                  <Row>
                    <TextInput value={draft.data.dir} placeholder={t("data.dir_placeholder")} onChange={(e) =>
                        setDraft((d) => ({ ...d, data: { ...d.data, dir: e.target.value } }))
                      } />
                    <Button onClick={() =>
                        void api.pickFolder().then((p) => {
                          if (p) setDraft((d) => ({ ...d, data: { ...d.data, dir: p } }));
                        })
                      }>
                      {t("settings.choose")}
                    </Button>
                    <Button disabled={!draft.data.dir} onClick={() => setDraft((d) => ({ ...d, data: { ...d.data, dir: "" } }))}>
                      {t("settings.reset")}
                    </Button>
                  </Row>
                  <span className="dim">{t("data.dir_hint")}</span>
                </Field>
                <Field variant="check">
                  <TextInput checked={draft.data.same_as_records} onChange={(e) =>
                      setDraft((d) => ({
                        ...d,
                        data: { ...d.data, same_as_records: e.target.checked },
                      }))
                    }  type="checkbox"/>
                  <Label>{t("data.same_as_records")}</Label>
                  <span className="dim">{t("data.same_as_records_hint")}</span>
                </Field>
              </Col>
            </Section>
            <Section title={t("settings.export_dir_title")}>
              <Col>
                <Field>
                  <Row>
                    <TextInput value={draft.export.dir} placeholder={t("settings.export_dir_placeholder")} onChange={(e) => setDraft((d) => ({ ...d, export: { ...d.export, dir: e.target.value } }))} />
                    <Button onClick={() =>
                        void api.pickFolder().then((p) => {
                          if (p) setDraft((d) => ({ ...d, export: { ...d.export, dir: p } }));
                        })
                      }>
                      {t("settings.choose")}
                    </Button>
                    <Button disabled={!draft.export.dir} onClick={() => setDraft((d) => ({ ...d, export: { ...d.export, dir: "" } }))}>
                      {t("settings.reset")}
                    </Button>
                  </Row>
                  <span className="dim">{t("settings.export_dir_hint")}</span>
                </Field>
                <Field variant="check">
                  <TextInput checked={draft.export.fast_copy} onChange={(e) =>
                      setDraft((d) => ({ ...d, export: { ...d.export, fast_copy: e.target.checked } }))
                    }  type="checkbox"/>
                  <Label>{t("settings.fast_copy")}</Label>
                  <span className="dim">{t("settings.fast_copy_hint")}</span>
                </Field>
              </Col>
            </Section>
          </>
        )}
        {tab === "deps" && <DepsPanel t={t} />}
        {tab === "help" && <HelpPanel t={t} />}
        {tab === "integration" && (
          <>
          <Section title={t("settings.obs")}>
            <ObsFields
              t={t}
              obs={draft.obs}
              onChange={(obs) => setDraft((d) => ({ ...d, obs }))}
            />
          </Section>
          <Section title={t("settings.ai")}>
            <Col>
              <Field>
                <Label>{t("settings.ai_provider")}</Label>
                <Select value={draft.ai.provider} onChange={(e) => {
                    const provider = e.target.value as AiConfig["provider"];
                    const base_url =
                      provider === "ollama" && !draft.ai.base_url
                        ? "http://localhost:11434"
                        : draft.ai.base_url;
                    setDraft({ ...draft, ai: { ...draft.ai, provider, base_url } });
                    setAiModels([]);
                    setAiHint(null);
                  }}>
                  <option value="none">{t("settings.ai_provider_none")}</option>
                  <option value="openai">OpenAI</option>
                  <option value="claude">Claude</option>
                  <option value="openrouter">OpenRouter</option>
                  <option value="ollama">Ollama</option>
                  <option value="custom">{t("settings.ai_provider_custom")}</option>
                </Select>
              </Field>
              {showAiKey && (
                <Field>
                  <Label>{t("settings.ai_api_key")}</Label>
                  <TextInput value={draft.ai.api_key} onChange={(e) => setDraft({ ...draft, ai: { ...draft.ai, api_key: e.target.value } })}  type="password"/>
                </Field>
              )}
              {showAiBaseUrl && (
                <Field>
                  <Label>{t("settings.ai_base_url")}</Label>
                  <TextInput value={draft.ai.base_url} placeholder={aiProvider === "ollama" ? "http://localhost:11434" : "https://"} onChange={(e) => setDraft({ ...draft, ai: { ...draft.ai, base_url: e.target.value } })} />
                </Field>
              )}
              <ChatFields
                t={t}
                chat={draft.chat}
                hideEnabled
                onChange={(chat) => setDraft((d) => ({ ...d, chat }))}
              />
              <Row>
                <Button onClick={checkAi}>
                  {t("settings.ai_check")}
                </Button>
                {aiResult && <span>{aiResult}</span>}
              </Row>
              {aiHint && (
                <Row>
                  <span className="dim">{aiHint}</span>
                </Row>
              )}
            </Col>
          </Section>
          <Section title={t("settings.mcp_section")}>
            <Col>
              <Switch
                checked={draft.mcp.enabled}
                onChange={(v) => setDraft({ ...draft, mcp: { ...draft.mcp, enabled: v } })}
                label={t("settings.mcp_enabled")}
              />
              <Field>
                <Label>{t("settings.mcp_port")}</Label>
                <TextInput min={1} max={65535} value={draft.mcp.port} onChange={(e) =>
                    setDraft({ ...draft, mcp: { ...draft.mcp, port: Math.min(65535, Math.max(1, Number(e.target.value) || 3210)) } })
                  }  type="number"/>
              </Field>
              <Field>
                <Label>{t("settings.mcp_endpoint")}</Label>
                <span>{`http://127.0.0.1:${draft.mcp.port}/mcp`}</span>
              </Field>
            </Col>
          </Section>
          </>
        )}
        {tab === "hotkeys" && (
          <>
            <Section title={t("settings.hotkeys_actions")}>
              <Col>
                {(
                  [
                    ["chat_overlay", "settings.hotkey_chat_overlay"],
                    ["stream", "settings.hotkey_stream"],
                    ["record", "settings.hotkey_record"],
                    ["both", "settings.hotkey_both"],
                  ] as const
                ).map(([key, label]) => (
                  <Row key={key}>
                    <Label>{t(label)}</Label>
                    <HotkeyButton
                      value={draft.hotkeys[key]}
                      capturing={capturing === `hk:${key}`}
                      capturingLabel={t("settings.capture_hotkey")}
                      emptyLabel={t("settings.assign_hotkey")}
                      onToggle={() => setCapturing(capturing === `hk:${key}` ? null : `hk:${key}`)}
                    />
                  </Row>
                ))}
                <span className="dim">{t("settings.hotkeys_hint")}</span>
              </Col>
            </Section>
            <Section title={t("settings.flags")}>
            <Row>
              <Button onClick={addFlag}>
                {t("settings.add_flag")}
              </Button>
              <Button onClick={() => void importFlags()}>
                {t("settings.import_flags")}
              </Button>
              <Button onClick={() => void exportFlags()}>
                {t("settings.export_flags")}
              </Button>
            </Row>
            {draft.flags.map((f) => (
              <Row key={f.id}>
                <TextInput value={f.emoji} onChange={(e) => patchFlag(f.id, { emoji: e.target.value })} />
                <TextInput value={f.name} onChange={(e) => patchFlag(f.id, { name: e.target.value })} />
                <HotkeyButton
                  value={f.hotkey}
                  capturing={capturing === f.id}
                  capturingLabel={t("settings.capture_hotkey")}
                  emptyLabel={t("settings.assign_hotkey")}
                  onToggle={() => setCapturing(capturing === f.id ? null : f.id)}
                />
                <IconButton title={t("settings.delete_flag")} onClick={() => setDraft((d) => ({ ...d, flags: d.flags.filter((x) => x.id !== f.id) }))}>
                  ✕
                </IconButton>
              </Row>
            ))}
          </Section>
          </>
        )}
        {tab === "apm" && (
          <ApmSettings
            t={t}
            apm={draft.apm}
            onChange={(apm: ApmConfig) => setDraft((d) => ({ ...d, apm }))}
          />
        )}
        {tab === "voice" && (
          <>
            <Section title={t("settings.audio_source")}>
              <Col>
                <Field>
                  <Label>{t("settings.audio_source")}</Label>
                  <Select value={draft.timeline.audio_source} onChange={(e) =>
                      setDraft((d) => ({
                        ...d,
                        timeline: {
                          ...d.timeline,
                          audio_source: e.target.value as AudioSource,
                        },
                      }))
                    }>
                    <option value="microphone">{t("settings.audio_source_mic")}</option>
                    <option value="video">{t("settings.audio_source_video")}</option>
                  </Select>
                  <span className="dim">{t("settings.audio_source_hint")}</span>
                </Field>
                {draft.timeline.audio_source === "video" && (
                  <Row>
                    <span className="dim">
                      {videoAudioBusy
                        ? t("tracks.analyzing", 0)
                        : !videoAudio || !videoAudio.processed
                          ? t("tracks.not_analyzed")
                          : videoAudio.stale
                            ? t("tracks.stale")
                            : t("tracks.analyzed")}
                    </span>
                    <Button onClick={onAnalyzeVideoAudio} disabled={videoAudioBusy}>
                      {t("tracks.analyze")}
                    </Button>
                  </Row>
                )}
              </Col>
            </Section>
            <MicSettings
              t={t}
              mic={draft.mic}
              onChange={(mic: MicConfig) => setDraft((d) => ({ ...d, mic }))}
            />
            <SttSettings
              t={t}
              stt={draft.stt}
              onChange={(stt: SttConfig) => setDraft((d) => ({ ...d, stt }))}
              aiModels={aiModels}
              onLoadModels={loadAiModels}
              aiHint={aiHint}
              transcribeModel={draft.ai.transcribe_model}
              onTranscribeModelChange={(transcribe_model) =>
                setDraft({ ...draft, ai: { ...draft.ai, transcribe_model } })
              }
            />
          </>
        )}
        {tab === "video" && (
          <>
            <Section title={t("settings.ai_model")}>
              <Col>
              <Field>
                <Label>{t("settings.ai_model")}</Label>
                <Row>
                  <ModelPicker
                    t={t}
                    value={draft.ai.model}
                    models={aiModels}
                    onChange={(model) => setDraft({ ...draft, ai: { ...draft.ai, model } })}
                  />
                  <Button onClick={loadAiModels}>
                    {t("settings.ai_load_models")}
                  </Button>
                </Row>
              </Field>
              </Col>
            </Section>
            <Section title={t("settings.export")}>
              <Col>
                <Row>
                  <Field>
                    <Label>{t("settings.container")}</Label>
                    <Select value={draft.export.container} onChange={(e) =>
                        setDraft((d) => ({
                          ...d,
                          export: { ...d.export, container: e.target.value as "mp4" | "mkv" },
                        }))
                      }>
                      <option value="mp4">mp4</option>
                      <option value="mkv">mkv</option>
                    </Select>
                    <span className="dim">{t("settings.container_hint")}</span>
                  </Field>
                  <Field>
                    <Label>{t("settings.codec")}</Label>
                    <Select value={draft.export.codec} disabled={draft.export.fast_copy} onChange={(e) =>
                        setDraft((d) => ({ ...d, export: { ...d.export, codec: e.target.value as "h264" | "h265" } }))
                      }>
                      <option value="h264">h264</option>
                      <option value="h265">h265</option>
                    </Select>
                    <span className="dim">{t("settings.codec_hint")}</span>
                  </Field>
                </Row>
                <Field>
                  <Label>{t("settings.quality", draft.export.quality)}</Label>
                  <TextInput min={0} max={100} value={draft.export.quality} disabled={draft.export.fast_copy} onChange={(e) =>
                      setDraft((d) => ({
                        ...d,
                        export: { ...d.export, quality: Number(e.target.value) },
                      }))
                    }  type="range"/>
                  <span className="dim">
                    {draft.export.fast_copy ? t("settings.quality_unused") : t("settings.quality_hint")}
                  </span>
                </Field>
                <Field variant="check">
                  <TextInput checked={draft.export.subtitles.enabled} disabled={draft.export.fast_copy} onChange={(e) =>
                      setDraft((d) => ({
                        ...d,
                        export: {
                          ...d.export,
                          subtitles: { ...d.export.subtitles, enabled: e.target.checked },
                        },
                      }))
                    }  type="checkbox"/>
                  <Label>{t("settings.subtitles")}</Label>
                  <span className="dim">
                    {draft.export.fast_copy ? t("settings.subtitles_unused") : t("settings.subtitles_hint")}
                  </span>
                </Field>
                {draft.export.subtitles.enabled && (
                  <>
                    <Field>
                      <Label>
                        {t("settings.subtitles_size", draft.export.subtitles.size)}
                      </Label>
                      <TextInput min={2} max={20} value={draft.export.subtitles.size} disabled={draft.export.fast_copy} onChange={(e) =>
                          setDraft((d) => ({
                            ...d,
                            export: {
                              ...d.export,
                              subtitles: { ...d.export.subtitles, size: Number(e.target.value) },
                            },
                          }))
                        }  type="range"/>
                    </Field>
                    <Field>
                      <Label>{t("settings.subtitles_position")}</Label>
                      <Select value={draft.export.subtitles.position} disabled={draft.export.fast_copy} onChange={(e) =>
                          setDraft((d) => ({
                            ...d,
                            export: {
                              ...d.export,
                              subtitles: {
                                ...d.export.subtitles,
                                position: e.target.value as SubtitlePosition,
                              },
                            },
                          }))
                        }>
                        <option value="bottom">{t("settings.subtitles_bottom")}</option>
                        <option value="top">{t("settings.subtitles_top")}</option>
                      </Select>
                    </Field>
                  </>
                )}
                <Field variant="check">
                  <TextInput checked={draft.export.watermark.enabled} disabled={draft.export.fast_copy} onChange={(e) =>
                      setDraft((d) => ({
                        ...d,
                        export: {
                          ...d.export,
                          watermark: { ...d.export.watermark, enabled: e.target.checked },
                        },
                      }))
                    }  type="checkbox"/>
                  <Label>{t("settings.watermark")}</Label>
                  <span className="dim">
                    {draft.export.fast_copy
                      ? t("settings.watermark_unused")
                      : t("settings.watermark_hint")}
                  </span>
                </Field>
                {draft.export.watermark.enabled && (
                  <>
                    <Row>
                      <TextInput value={draft.export.watermark.image} readOnly placeholder={t("settings.watermark_image")} />
                      <Button disabled={draft.export.fast_copy} onClick={() => {
                          void api.pickFile("image").then((path) => {
                            if (path) {
                              setDraft((d) => ({
                                ...d,
                                export: {
                                  ...d.export,
                                  watermark: { ...d.export.watermark, image: path },
                                },
                              }));
                            }
                          });
                        }}>
                        {t("settings.watermark_pick")}
                      </Button>
                    </Row>
                    <Field>
                      <Label>
                        {t("settings.watermark_x", Math.round(draft.export.watermark.x * 100))}
                      </Label>
                      <TextInput min={0} max={100} value={Math.round(draft.export.watermark.x * 100)} disabled={draft.export.fast_copy} onChange={(e) =>
                          setDraft((d) => ({
                            ...d,
                            export: {
                              ...d.export,
                              watermark: {
                                ...d.export.watermark,
                                x: Number(e.target.value) / 100,
                              },
                            },
                          }))
                        }  type="range"/>
                    </Field>
                    <Field>
                      <Label>
                        {t("settings.watermark_y", Math.round(draft.export.watermark.y * 100))}
                      </Label>
                      <TextInput min={0} max={100} value={Math.round(draft.export.watermark.y * 100)} disabled={draft.export.fast_copy} onChange={(e) =>
                          setDraft((d) => ({
                            ...d,
                            export: {
                              ...d.export,
                              watermark: {
                                ...d.export.watermark,
                                y: Number(e.target.value) / 100,
                              },
                            },
                          }))
                        }  type="range"/>
                    </Field>
                    <Field>
                      <Label>
                        {t("settings.watermark_scale", Math.round(draft.export.watermark.scale * 100))}
                      </Label>
                      <TextInput min={2} max={50} value={Math.round(draft.export.watermark.scale * 100)} disabled={draft.export.fast_copy} onChange={(e) =>
                          setDraft((d) => ({
                            ...d,
                            export: {
                              ...d.export,
                              watermark: {
                                ...d.export.watermark,
                                scale: Number(e.target.value) / 100,
                              },
                            },
                          }))
                        }  type="range"/>
                    </Field>
                    <Field>
                      <Label>
                        {t("settings.watermark_opacity", Math.round(draft.export.watermark.opacity * 100))}
                      </Label>
                      <TextInput min={0} max={100} value={Math.round(draft.export.watermark.opacity * 100)} disabled={draft.export.fast_copy} onChange={(e) =>
                          setDraft((d) => ({
                            ...d,
                            export: {
                              ...d.export,
                              watermark: {
                                ...d.export.watermark,
                                opacity: Number(e.target.value) / 100,
                              },
                            },
                          }))
                        }  type="range"/>
                    </Field>
                  </>
                )}
              </Col>
            </Section>
            <Section title={t("dynamic.analysis")}>
              <DynamicSettings
                t={t}
                value={draft.dynamic}
                onChange={(dynamic) => setDraft((d) => ({ ...d, dynamic }))}
              />
            </Section>
          </>
        )}
        {tab === "timeline" && (
          <>
            <Section title={t("timeline.style")}>
              <Col>
                <Row>
                  <Field variant="radio">
                    <TextInput name="heat-style" checked={draft.timeline.style === "bars"} onChange={() =>
                        setDraft((d) => ({ ...d, timeline: { ...d.timeline, style: "bars" } }))
                      }  type="radio"/>
                    {t("timeline.style_bars")}
                  </Field>
                  <Field variant="radio">
                    <TextInput name="heat-style" checked={draft.timeline.style === "curve"} onChange={() =>
                        setDraft((d) => ({ ...d, timeline: { ...d.timeline, style: "curve" } }))
                      }  type="radio"/>
                    {t("timeline.style_curve")}
                  </Field>
                  <Field variant="radio">
                    <TextInput name="heat-style" checked={draft.timeline.style === "filled"} onChange={() =>
                        setDraft((d) => ({ ...d, timeline: { ...d.timeline, style: "filled" } }))
                      }  type="radio"/>
                    {t("timeline.style_filled")}
                  </Field>
                </Row>
                <Field>
                  <Label>
                    {t("timeline.opacity", draft.timeline.opacity)}
                  </Label>
                  <TextInput min={0} max={100} value={draft.timeline.opacity} onChange={(e) =>
                      setDraft((d) => ({
                        ...d,
                        timeline: { ...d.timeline, opacity: Number(e.target.value) },
                      }))
                    }  type="range"/>
                  <span className="dim">{t("timeline.opacity_hint")}</span>
                </Field>
                <Field>
                  <Label>{t("timeline.colors")}</Label>
                  <div className="color-grid">
                    {(
                      [
                        ["color_flags", "timeline.color_flags"],
                        ["color_apm", "timeline.color_apm"],
                        ["color_mic", "timeline.color_mic"],
                        ["color_dyn", "timeline.color_dyn"],
                      ] as const
                    ).map(([key, labelKey]) => (
                      <label key={key} className="color-field">
                        <TextInput value={draft.timeline[key]} onChange={(e) =>
                            setDraft((d) => ({
                              ...d,
                              timeline: { ...d.timeline, [key]: e.target.value },
                            }))
                          }  type="color"/>
                        <span className="track-key" data-track={key.replace("color_", "")}>{t(labelKey)}</span>
                      </label>
                    ))}
                  </div>
                </Field>
              </Col>
            </Section>
          </>
        )}
        </div>
        {error && <Notice>{error}</Notice>}
        <div className="modal-actions">
          {!dirty && <span className="dim">{t("settings.saved")}</span>}
          <Button onClick={() => onClose()}>{t("settings.cancel")}</Button>
          <Button variant="primary" onClick={save}>
            {t("settings.save")}
          </Button>
        </div>
    </Modal>
  );
}
