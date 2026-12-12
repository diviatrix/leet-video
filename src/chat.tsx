import ErrorPopup from "./ErrorPopup";
import { installErrorHandlers, reportError } from "./errors";
import { useEffect, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { IconButton } from "./ui/kit";
import { useTauriEvent } from "./useTauriEvent";
import { api } from "./api";
import { makeT, type TFn } from "./i18n";
import type { ChatMessage } from "./types";
import "./styles.css";

installErrorHandlers();

const authorVar = (el: HTMLElement | null, color: string) => {
  if (el) el.style.setProperty("--chat-author-color", color.trim() || "#94a3b8");
};

export default function ChatOverlay() {
  const [messages, setMessages] = useState<ChatMessage[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [configured, setConfigured] = useState<boolean | null>(null);
  const [t, setT] = useState<TFn>(() => makeT("en"));
  const listRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    let alive = true;
    void api
      .getConfig()
      .then((cfg) => {
        if (!alive) return;
        setT(makeT(cfg.ui.language));
        setConfigured(cfg.chat.channel.trim().length > 0);
        document.documentElement.style.setProperty("--chat-bg-alpha", String(cfg.chat.opacity));
      })
      .catch((e) => {
        if (alive) setError(String(e));
        reportError(e);
      });
    return () => {
      alive = false;
    };
  }, []);
  useTauriEvent<ChatMessage>("chat-message", (payload) => {
    setMessages((cur) => [...cur.slice(-199), payload]);
  });
  useTauriEvent<string>("chat-error", setError);

  useEffect(() => {
    const el = listRef.current;
    if (el) el.scrollTop = el.scrollHeight;
  }, [messages]);

  return (
    <>
    <ErrorPopup t={t} />
    <div className="chat-window">
      <div className="chat-head" data-tauri-drag-region>
        <span data-tauri-drag-region>{t("chat.overlay_title")}</span>
        <IconButton
          title={t("chat.hide")}
          onClick={() =>
            void api.chatOverlayClose().catch((e) => {
              reportError(e);
              setError(String(e));
            })
          }
        >
          ✕
        </IconButton>
      </div>
      {error && <div className="chat-error">{error}</div>}
      {configured === false && <div className="chat-hint">{t("chat.no_channel")}</div>}
      <div className="chat-list" ref={listRef}>
        {messages.map((m, i) => (
          <div className="chat-row" key={`${m.author}-${i}`}>
            <span className="chat-author" ref={(el) => authorVar(el, m.color)}>
              {m.author}
            </span>
            <span className="chat-text">{m.text}</span>
          </div>
        ))}
      </div>
    </div>
    </>
  );
}

createRoot(document.getElementById("root")!).render(<ChatOverlay />);
