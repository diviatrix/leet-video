import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "./api";
import { makeT, type TFn } from "./i18n";
import type { ChatMessage } from "./types";
import "./styles.css";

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
    const offs: Array<() => void> = [];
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
      });
    void listen<ChatMessage>("chat-message", (e) => {
      setMessages((cur) => [...cur.slice(-199), e.payload]);
    }).then((u) => offs.push(u));
    void listen<string>("chat-error", (e) => {
      setError(e.payload);
    }).then((u) => offs.push(u));
    return () => {
      alive = false;
      for (const off of offs) off();
    };
  }, []);

  useEffect(() => {
    const el = listRef.current;
    if (el) el.scrollTop = el.scrollHeight;
  }, [messages]);

  return (
    <div className="chat-window">
      <div className="chat-head" data-tauri-drag-region>
        <span data-tauri-drag-region>{t("chat.overlay_title")}</span>
        <button
          type="button"
          className="icon-btn"
          title={t("chat.hide")}
          onClick={() => void api.chatOverlayClose().catch((e) => setError(String(e)))}
        >
          ✕
        </button>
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
  );
}
