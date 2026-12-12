import { reportError } from "./errors";
import { useEffect, useState } from "react";
import { Button, Col, Label, Row, Section } from "./ui/kit";
import { api } from "./api";
import type { TFn } from "./i18n";
import type { Config, StreamSettingsInfo } from "./types";
import Modal from "./ui/Modal";
import ObsFields from "./ui/ObsFields";
import ChatFields from "./ui/ChatFields";

interface Props {
  t: TFn;
  config: Config;
  onClose: () => void;
  onConfirm: (draft: Config) => Promise<void>;
}

export default function StreamDialog({ t, config, onClose, onConfirm }: Props) {
  const [draft, setDraft] = useState<Config>(config);
  const [info, setInfo] = useState<StreamSettingsInfo | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let alive = true;
    void api
      .streamSettings()
      .then((res) => {
        if (alive) setInfo(res);
      })
      .catch((e) => {
        if (alive) setError(String(e));
      });
    return () => {
      alive = false;
    };
  }, []);

  const confirm = () => {
    setBusy(true);
    setError(null);
    onConfirm(draft)
      .then(() => onClose())
      .catch((e) => {
        reportError(e);
        setError(String(e));
      })
      .finally(() => setBusy(false));
  };

  return (
    <Modal
      title={t("stream_dialog.title")}
      closeTitle={t("stream_dialog.cancel")}
      closeButton
      backdropCloses
      onClose={onClose}
    >
      <Section title={t("stream_dialog.destination")}>
        {info && !info.connected && <div className="notice">{info.error ?? t("stream_dialog.no_obs")}</div>}
        {info?.connected && (
          <Col>
            <Row>
              <Label>{t("stream_dialog.service")}</Label>
              <span>{info.service || "—"}</span>
            </Row>
            <Row>
              <Label>{t("stream_dialog.server")}</Label>
              <span>{info.server || "—"}</span>
            </Row>
            <Row>
              <Label>{t("stream_dialog.key")}</Label>
              <span>{info.key_set ? t("stream_dialog.key_set") : t("stream_dialog.key_missing")}</span>
            </Row>
            <Row>
              <Label>{t("stream_dialog.canvas")}</Label>
              <span>
                {info.width}×{info.height} @ {Math.round(info.fps)} fps
              </span>
            </Row>
          </Col>
        )}
      </Section>
      <Section title={t("settings.obs")}>
        <ObsFields t={t} obs={draft.obs} onChange={(obs) => setDraft((d) => ({ ...d, obs }))} />
      </Section>
      <Section title={t("chat.title")}>
        <ChatFields t={t} chat={draft.chat} onChange={(chat) => setDraft((d) => ({ ...d, chat }))} />
      </Section>
      <div className="dim">{t("stream_dialog.check_hint")}</div>
      {error && <div className="notice">{error}</div>}
      <Row>
        <Button onClick={onClose}>
          {t("stream_dialog.cancel")}
        </Button>
        <Button onClick={confirm} disabled={busy}>
          {t("stream_dialog.go_live")}
        </Button>
      </Row>
    </Modal>
  );
}
