import { api } from "./api";
import type { TFn } from "./i18n";
import type { ChatConfig, Config } from "./types";
import { Button, CheckboxField, Col, Panel, PanelBody, PanelHead, Row, SelectField, SliderField } from "./ui/kit";

interface Props {
  t: TFn;
  config: Config;
  onChange: (next: Config) => void;
}

export default function OverlayPanel({ t, config, onChange }: Props) {
  const chat = config.chat;
  const wm = config.export.watermark;
  const subs = config.export.subtitles;
  const setChat = (patch: Partial<ChatConfig>) =>
    onChange({ ...config, chat: { ...chat, ...patch } });
  const setWm = (patch: Partial<typeof wm>) =>
    onChange({ ...config, export: { ...config.export, watermark: { ...wm, ...patch } } });
  const setSubs = (patch: Partial<typeof subs>) =>
    onChange({ ...config, export: { ...config.export, subtitles: { ...subs, ...patch } } });
  return (
    <Panel>
      <PanelHead>
        <h3>{t("overlay.title")}</h3>
      </PanelHead>
      <PanelBody>
      <Col>
        <h4>{t("chat.title")}</h4>
        <CheckboxField
          label={t("chat.enabled")}
          checked={chat.enabled}
          onChange={(enabled) => setChat({ enabled })}
        />
        <Row>
          <Button onClick={() => void api.chatOverlayOpen()}>
            {t("chat.show")}
          </Button>
          <Button onClick={() => void api.chatOverlayClose()}>
            {t("chat.hide")}
          </Button>
        </Row>
        <SliderField
          label={t("overlay.chat_x")}
          value={Math.round(chat.x * 100)}
          min={0}
          max={100}
          onChange={(v) => setChat({ x: v / 100 })}
        />
        <SliderField
          label={t("overlay.chat_y")}
          value={Math.round(chat.y * 100)}
          min={0}
          max={100}
          onChange={(v) => setChat({ y: v / 100 })}
        />
        <SliderField
          label={t("overlay.chat_w")}
          value={Math.round(chat.w * 100)}
          min={5}
          max={100}
          onChange={(v) => setChat({ w: v / 100 })}
        />
        <SliderField
          label={t("overlay.chat_h")}
          value={Math.round(chat.h * 100)}
          min={5}
          max={100}
          onChange={(v) => setChat({ h: v / 100 })}
        />
        <SliderField
          label={t("chat.opacity")}
          value={Math.round(chat.opacity * 100)}
          min={5}
          max={100}
          onChange={(v) => setChat({ opacity: v / 100 })}
        />
        <h4>{t("settings.watermark")}</h4>
        <SliderField
          label={t("settings.watermark_x", String(Math.round(wm.x * 100)))}
          value={Math.round(wm.x * 100)}
          min={0}
          max={100}
          onChange={(v) => setWm({ x: v / 100 })}
        />
        <SliderField
          label={t("settings.watermark_y", String(Math.round(wm.y * 100)))}
          value={Math.round(wm.y * 100)}
          min={0}
          max={100}
          onChange={(v) => setWm({ y: v / 100 })}
        />
        <SliderField
          label={t("settings.watermark_scale", String(Math.round(wm.scale * 100)))}
          value={Math.round(wm.scale * 100)}
          min={2}
          max={100}
          onChange={(v) => setWm({ scale: v / 100 })}
        />
        <SliderField
          label={t("settings.watermark_opacity", String(Math.round(wm.opacity * 100)))}
          value={Math.round(wm.opacity * 100)}
          min={5}
          max={100}
          onChange={(v) => setWm({ opacity: v / 100 })}
        />
        <h4>{t("overlay.subtitles")}</h4>
        <SliderField
          label={t("settings.subtitles_size", String(subs.size))}
          value={subs.size}
          min={2}
          max={20}
          onChange={(size) => setSubs({ size })}
        />
        <SelectField
          label={t("settings.subtitles_position")}
          value={subs.position}
          onChange={(position) =>
            setSubs({ position: position === "top" ? "top" : "bottom" })
          }
          options={[
            { value: "bottom", label: t("settings.subtitles_bottom") },
            { value: "top", label: t("settings.subtitles_top") },
          ]}
        />
      </Col>
      </PanelBody>
    </Panel>
  );
}
