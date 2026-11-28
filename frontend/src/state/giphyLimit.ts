import { useEffect, useState } from "react";
import { create } from "zustand";

/**
 * How long GIPHY calls stay paused after the `n`th `429` in a row (`docs/design/frontend.md`
 * §18.4): 10 s, then 30 s, then doubling (1 min, 2 min, 4 min…), capped at an hour because
 * GIPHY's allowance is hourly. GIPHY doesn't say when its window resets, so this probes for it.
 */
const FIRST_BACKOFF_MS = 10_000;
const SECOND_BACKOFF_MS = 30_000;
export const MAX_BACKOFF_MS = 60 * 60_000;

export function giphyBackoffMs(consecutive429s: number): number {
  if (consecutive429s <= 1) return FIRST_BACKOFF_MS;
  const ms = SECOND_BACKOFF_MS * 2 ** (consecutive429s - 2);
  return Math.min(ms, MAX_BACKOFF_MS);
}

interface State {
  /** Epoch ms the current pause ends, or `null` when none is active. */
  until: number | null;
  /** `429`s in a row with no successful call between them; sets the next pause's length. */
  consecutive429s: number;
  /** A `429` from either search or a display lookup starts the next, longer pause. */
  markRateLimited: () => void;
  /** Any successful GIPHY response: the allowance is back, so the backoff starts over. */
  markSucceeded: () => void;
  /** Not persisted — a reload clears it (`docs/design/frontend.md` §18.4). */
  clear: () => void;
}

/**
 * The shared, in-memory `giphyLimit` store (`docs/design/frontend.md` §18.4): every GIPHY call —
 * search or the batched display lookup — checks this first, and a `429` from either one pauses
 * both.
 */
export const useGiphyLimit = create<State>((set, get) => ({
  until: null,
  consecutive429s: 0,
  markRateLimited: () => {
    const consecutive429s = get().consecutive429s + 1;
    set({ consecutive429s, until: Date.now() + giphyBackoffMs(consecutive429s) });
  },
  markSucceeded: () => {
    if (get().consecutive429s !== 0 || get().until !== null) {
      set({ consecutive429s: 0, until: null });
    }
  },
  clear: () => set({ until: null, consecutive429s: 0 }),
}));

/** Whether a pause is active right now (a plain read, outside a component). */
export function isGiphyRateLimited(): boolean {
  const until = useGiphyLimit.getState().until;
  return until !== null && until > Date.now();
}

/** Milliseconds left in the pause, or 0 when none is active. */
export function giphyLimitRemainingMs(): number {
  const until = useGiphyLimit.getState().until;
  return until === null ? 0 : Math.max(0, until - Date.now());
}

/** The copy every paused GIF surface shares, so the reason reads the same everywhere (§18.4). */
export const GIPHY_PAUSED_HEADLINE = "GIFs are temporarily disabled";
export const GIPHY_PAUSED_REASON =
  "This site has reached GIPHY's limit on requests, which is shared by everyone using it.";

/** The attach menu's GIF item subtitle while paused. */
export function giphyPausedSubtitle(retryIn: string): string {
  return `Temporarily disabled · GIPHY limit reached · back in ${retryIn}`;
}

/** "10s", "45s", "2 min": how long until GIFs are retried. */
export function formatRetryIn(ms: number): string {
  const seconds = Math.max(1, Math.ceil(ms / 1000));
  return seconds < 60 ? `${seconds}s` : `${Math.ceil(seconds / 60)} min`;
}

/**
 * The pause as a component sees it. While one is active it re-renders the caller every second
 * (the countdown is in seconds for the short first pauses), and once more when it ends, so a
 * disabled control re-enables, and a waiting retry fires, without some other re-render.
 */
export function useGiphyCooldown(): { rateLimited: boolean; retryIn: string } {
  const until = useGiphyLimit((s) => s.until);
  const [, setTick] = useState(0);

  useEffect(() => {
    if (until === null) return;
    const remaining = until - Date.now();
    if (remaining <= 0) return;
    const interval = setInterval(() => setTick((t) => t + 1), 1000);
    const end = setTimeout(() => setTick((t) => t + 1), remaining + 50);
    return () => {
      clearInterval(interval);
      clearTimeout(end);
    };
  }, [until]);

  const remainingMs = until === null ? 0 : Math.max(0, until - Date.now());
  return { rateLimited: remainingMs > 0, retryIn: formatRetryIn(remainingMs) };
}
