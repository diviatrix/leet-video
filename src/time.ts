// Форматирование и разбор таймкодов — зеркало st-core::timefmt.
export function fmtHms(seconds: number): string {
  const totalMs = Math.round(Math.max(0, seconds) * 1000);
  const ms = totalMs % 1000;
  const totalS = Math.floor(totalMs / 1000);
  const s = totalS % 60;
  const m = Math.floor(totalS / 60) % 60;
  const h = Math.floor(totalS / 3600);
  const p = (n: number) => String(n).padStart(2, "0");
  return `${p(h)}:${p(m)}:${p(s)}.${String(ms).padStart(3, "0")}`;
}

export function fmtShort(seconds: number): string {
  const totalS = Math.floor(Math.max(0, seconds));
  const s = totalS % 60;
  const m = Math.floor(totalS / 60) % 60;
  const h = Math.floor(totalS / 3600);
  const p = (n: number) => String(n).padStart(2, "0");
  return h > 0 ? `${h}:${p(m)}:${p(s)}` : `${m}:${p(s)}`;
}

export function parseHms(input: string): number | null {
  const parts = input.trim().split(":");
  if (parts.length === 0 || parts.length > 3) return null;
  const nums: number[] = [];
  for (const part of parts) {
    const v = Number(part.trim());
    if (!Number.isFinite(v) || v < 0) return null;
    nums.push(v);
  }
  switch (nums.length) {
    case 1:
      return nums[0];
    case 2:
      return nums[0] * 60 + nums[1];
    default:
      return nums[0] * 3600 + nums[1] * 60 + nums[2];
  }
}

export function basename(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}

export function stem(path: string): string {
  const base = basename(path);
  const dot = base.lastIndexOf(".");
  return dot > 0 ? base.slice(0, dot) : base;
}
