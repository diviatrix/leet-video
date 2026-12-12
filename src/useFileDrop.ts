import { useEffect } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";

export function useFileDrop(
  ref: React.RefObject<HTMLElement | null>,
  onPaths: (paths: string[], clientX: number, clientY: number) => void,
) {
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    let unlisten: (() => void) | null = null;
    void getCurrentWebview()
      .onDragDropEvent((event) => {
        if (event.payload.type !== "drop") return;
        const pos = event.payload.position;
        const rect = el.getBoundingClientRect();
        const dpr = window.devicePixelRatio || 1;
        const x = pos.x / dpr;
        const y = pos.y / dpr;
        if (x < rect.left || x > rect.right || y < rect.top || y > rect.bottom) return;
        if (event.payload.paths.length > 0) onPaths(event.payload.paths, x, y);
      })
      .then((fn) => {
        unlisten = fn;
      });
    return () => {
      if (unlisten) unlisten();
    };
  }, [ref, onPaths]);
}
