import { useEffect, useState } from "react";

export function usePaneSize(
  key: string,
  fallback: number,
  opts: { min?: number; cssVar?: string } = {},
): [number, (v: number) => void] {
  const min = opts.min ?? 0;
  const [size, setSize] = useState(() => {
    const saved = Number(localStorage.getItem(key));
    return Number.isFinite(saved) && saved >= min ? saved : fallback;
  });
  useEffect(() => {
    localStorage.setItem(key, String(size));
    if (opts.cssVar) document.documentElement.style.setProperty(opts.cssVar, `${size}px`);
  }, [key, size, opts.cssVar]);
  return [size, setSize];
}
