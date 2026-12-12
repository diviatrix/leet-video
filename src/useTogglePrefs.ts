import { useEffect, useState } from "react";

const KEYS = [
  "showFlags",
  "showApm",
  "showMic",
  "showDynamic",
  "showHighlights",
  "showTranscript",
  "showClips",
  "markersLocked",
] as const;

export function useTogglePrefs() {
  const [showFlags, setShowFlags] = useState(() => localStorage.getItem("showFlags") !== "0");
  const [showApm, setShowApm] = useState(() => localStorage.getItem("showApm") !== "0");
  const [showMic, setShowMic] = useState(() => localStorage.getItem("showMic") === "1");
  const [markersLocked, setMarkersLocked] = useState(
    () => localStorage.getItem("markersLocked") !== "0",
  );
  const [showDynamic, setShowDynamic] = useState(
    () => localStorage.getItem("showDynamic") !== "0",
  );
  const [showHighlights, setShowHighlights] = useState(
    () => localStorage.getItem("showHighlights") !== "0",
  );
  const [showTranscript, setShowTranscript] = useState(
    () => localStorage.getItem("showTranscript") !== "0",
  );
  const [showClips, setShowClips] = useState(() => localStorage.getItem("showClips") !== "0");
  const values = { showFlags, showApm, showMic, showDynamic, showHighlights, showTranscript, showClips, markersLocked };
  useEffect(() => {
    for (const key of KEYS) {
      localStorage.setItem(key, values[key] ? "1" : "0");
    }
  }, [showFlags, showApm, showMic, showDynamic, showHighlights, showTranscript, showClips, markersLocked]);
  return {
    showFlags,
    setShowFlags,
    showApm,
    setShowApm,
    showMic,
    setShowMic,
    markersLocked,
    setMarkersLocked,
    showDynamic,
    setShowDynamic,
    showHighlights,
    setShowHighlights,
    showTranscript,
    setShowTranscript,
    showClips,
    setShowClips,
  };
}
