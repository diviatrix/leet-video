import { api } from "./api";
import type { TFn } from "./i18n";
import type { ChatConfig, Config } from "./types";
import { Button, CheckboxField, Col, Panel, PanelBody, PanelHead, Row, SliderField } from "./ui/kit";

interface Props {
  t: TFn;
  config: Config;
  onChange: (next: Config) => void;
}

export default function OverlayPanel({ t, config, onChange }: Props) {
  const chat = config.chat;
  const setChat = (patch: Partial<ChatConfig>) =>
    onChange({ ...config, chat: { ...chat, ...patch } });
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
      </Col>
      </PanelBody>
    </Panel>
  );
}
