import { useCallback, useState } from "react";

/** Tracks which operations are still running, each under its own key. */
export function useProgress() {
  const [running, setRunning] = useState<ReadonlySet<string>>(new Set());
  const track = useCallback(async (key: string, work: () => Promise<void>) => {
    setRunning((old) => new Set(old).add(key));
    try { await work(); }
    finally { setRunning((old) => { const next = new Set(old); next.delete(key); return next; }); }
  }, []);
  return { running, track };
}
