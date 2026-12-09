import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "./api";
import type { TFn } from "./i18n";
import { fmtShort } from "./time";
import type { TranscriptFile } from "./types";

interface Props {
  t: TFn;
  timelinePath: string;
  videoPath: string | null;
  onPickPhrase: (start: number, end: number) => void;
}

export default function TranscriptPanel({ t, timelinePath, videoPath, onPickPhrase }: Props) {
  const [transcript, setTranscript] = useState<TranscriptFile | null>(null);
  const [query, setQuery] = useState("");
  const [busy, setBusy] = useState(false);
  const [progress, setProgress] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api.loadTranscript(timelinePath).then(setTranscript).catch(() => setTranscript(null));
  }, [timelinePath]);

  useEffect(() => {
    const un = listen<{ chunk: number; chunks: number }>("transcribe-progress", (e) => {
      setProgress(t("transcript.progress", String(e.payload.chunk), String(e.payload.chunks)));
    });
    return () => {
      void un.then((f) => f());
    };
  }, [t]);

  const run = () => {
    if (!videoPath) return;
    setBusy(true);
    setError(null);
    setProgress(t("transcript.progress", "0", "…"));
    api
      .transcribe(videoPath, timelinePath)
      .then(() => api.loadTranscript(timelinePath))
      .then((file) => {
        setTranscript(file);
        setBusy(false);
        setProgress(null);
      })
      .catch((e) => {
        setError(String(e));
        setBusy(false);
        setProgress(null);
      });
  };

  const q = query.trim().toLowerCase();
  const segments = (transcript?.segments ?? []).filter((s) => !q || s.text.toLowerCase().includes(q));

  return (
    <div className="transcript">
      <h3>{t("transcript.title")}</h3>
      <div className="form-row">
        <button onClick={run} disabled={!videoPath || busy}>
          {t("transcript.transcribe")}
        </button>
        <span className="dim">
          {progress ?? (transcript ? t("transcript.pick_hint") : t("transcript.empty"))}
        </span>
      </div>
      {error && <div className="bad">{error}</div>}
      {transcript && (
        <>
          <div className="form-row">
            <input
              value={query}
              placeholder={t("transcript.search")}
              onChange={(e) => setQuery(e.target.value)}
            />
          </div>
          <div className="transcript-list">
            {segments.map((s, i) => (
              <button
                type="button"
                key={`${s.start}-${i}`}
                className="transcript-row"
                onClick={() => onPickPhrase(s.start, s.end)}
              >
                <span className="transcript-time">{fmtShort(s.start)}</span>
                <span>{s.text}</span>
              </button>
            ))}
          </div>
        </>
      )}
    </div>
  );
}
