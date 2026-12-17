import { useEffect, useState } from "react";
import { api } from "./api";
import { reportError } from "./errors";
import type { HighlightItem, TranscriptSegment } from "./types";

export function useProjectMedia(videoPath: string | null, timelinePath: string | null) {
  const [highlights, setHighlights] = useState<HighlightItem[]>([]);
  const [highlightsAiUsed, setHighlightsAiUsed] = useState(false);
  const [transcriptSegments, setTranscriptSegments] = useState<TranscriptSegment[]>([]);

  useEffect(() => {
    let alive = true;
    if (!videoPath) {
      setHighlights([]);
      setHighlightsAiUsed(false);
      return () => {
        alive = false;
      };
    }
    api
      .loadHighlights(videoPath)
      .then((result) => {
        if (!alive) return;
        setHighlights(result.items);
        setHighlightsAiUsed(result.aiUsed);
      })
      .catch((error) => {
        if (!alive) return;
        reportError(error);
        setHighlights([]);
        setHighlightsAiUsed(false);
      });
    return () => {
      alive = false;
    };
  }, [videoPath]);

  useEffect(() => {
    let alive = true;
    if (!timelinePath) {
      setTranscriptSegments([]);
      return () => {
        alive = false;
      };
    }
    api
      .loadTranscript(timelinePath)
      .then((result) => {
        if (alive) setTranscriptSegments(result?.segments ?? []);
      })
      .catch((error) => {
        if (!alive) return;
        reportError(error);
        setTranscriptSegments([]);
      });
    return () => {
      alive = false;
    };
  }, [timelinePath]);

  return {
    highlights,
    highlightsAiUsed,
    transcriptSegments,
    setHighlights,
    setHighlightsAiUsed,
    setTranscriptSegments,
  };
}
