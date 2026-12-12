import type { TFn } from "../i18n";
import type { ChatConfig } from "../types";
import { CheckboxField, SelectField, TextField } from "./fields";

interface Props {
  t: TFn;
  chat: ChatConfig;
  hideEnabled?: boolean;
  onChange: (chat: ChatConfig) => void;
}

export default function ChatFields({ t, chat, hideEnabled, onChange }: Props) {
  const twitch = chat.platform === "twitch";
  return (
    <div className="form-col">
      {!hideEnabled && (
        <CheckboxField
          label={t("chat.enabled")}
          checked={chat.enabled}
          onChange={(enabled) => onChange({ ...chat, enabled })}
        />
      )}
      <SelectField
        label={t("chat.platform")}
        value={chat.platform}
        onChange={(platform) =>
          onChange({ ...chat, platform: platform === "youtube" ? "youtube" : "twitch" })
        }
        options={[
          { value: "twitch", label: "Twitch" },
          { value: "youtube", label: "YouTube" },
        ]}
      />
      <TextField
        label={t(twitch ? "chat.channel_twitch" : "chat.channel_youtube")}
        hint={t(twitch ? "chat.channel_twitch_hint" : "chat.channel_youtube_hint")}
        value={chat.channel}
        onChange={(channel) => onChange({ ...chat, channel })}
      />
    </div>
  );
}
