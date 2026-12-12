import { useState } from "react";
import type { TrackerStatus } from "./types";

export function useTrackerStatus() {
  const [status, setStatus] = useState<TrackerStatus | null>(null);
  const tracking = !!status && (status.recording || status.streaming);
  return { status, setStatus, tracking };
}
