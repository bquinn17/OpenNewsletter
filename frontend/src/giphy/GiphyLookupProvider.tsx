import { createContext, useContext, useEffect, useMemo, type ReactNode } from "react";
import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { env } from "../env";
import { useGiphyCooldown } from "../state/giphyLimit";
import {
  getGifsByIds,
  GiphyOfflineError,
  GiphyRateLimitedError,
  type GiphyGif,
} from "./giphyClient";

export type GiphyLookupEntry =
  | { status: "loading" }
  | { status: "rate-limited" }
  | { status: "offline" }
  | { status: "error" }
  /** `gif: null` means GIPHY no longer returns this id — "GIF unavailable" (`docs/design/frontend.md` §18.3). */
  | { status: "ready"; gif: GiphyGif | null };

type ContextValue = {
  get: (id: string) => GiphyLookupEntry;
  reload: () => void;
};

const GiphyLookupContext = createContext<ContextValue | null>(null);

/** The resolved GIF for one `giphy:{id}` token, from the nearest `GiphyLookupProvider`. */
export function useGiphyGif(id: string): GiphyLookupEntry {
  const ctx = useContext(GiphyLookupContext);
  return ctx ? ctx.get(id) : { status: "loading" };
}

/** Re-runs the nearest provider's one batched lookup — the offline and error cards' **Retry**. */
export function useGiphyReload(): () => void {
  const ctx = useContext(GiphyLookupContext);
  return ctx ? ctx.reload : () => {};
}

type Props = { ids: string[]; children: ReactNode };

/**
 * One batched `GET https://api.giphy.com/v1/gifs?ids=…` per page (`docs/design/frontend.md`
 * §18.3): `ids` is every `giphy:` id the page renders, across every answer and comment, collected
 * once by the caller (e.g. `NewsletterPage`). A page with no GIFs, or a build with no
 * `VITE_GIPHY_API_KEY`, makes no call. Cached with `staleTime: Infinity` in React Query memory
 * only — never persisted, so re-opening the page in a new session re-fetches, but returning to it
 * in the same session costs nothing.
 *
 * When `ids` changes (a GIF comment was just posted), the previous batch stays on screen while
 * the new one loads, so only the new id shows a spinner.
 */
export function GiphyLookupProvider({ ids, children }: Props) {
  const sortedIds = useMemo(() => [...new Set(ids)].sort(), [ids]);
  const { rateLimited } = useGiphyCooldown();
  const {
    data: gifs,
    isLoading,
    isFetching,
    isPlaceholderData,
    error,
    refetch,
  } = useQuery({
    queryKey: ["giphyLookup", sortedIds],
    queryFn: () => getGifsByIds(sortedIds),
    enabled: sortedIds.length > 0 && !!env.giphyApiKey,
    staleTime: Infinity,
    retry: false,
    placeholderData: keepPreviousData,
  });

  // A lookup refused for the rate limit retries itself when the shared pause ends (§18.4). If that
  // retry gets a `429` too, the next pause is longer, and this fires again when it ends.
  const waitingOnLimit = error instanceof GiphyRateLimitedError;
  useEffect(() => {
    if (waitingOnLimit && !rateLimited) void refetch();
  }, [waitingOnLimit, rateLimited, refetch]);

  const byId = useMemo(() => new Map((gifs ?? []).map((g) => [g.id, g])), [gifs]);

  const value = useMemo<ContextValue>(
    () => ({
      get(id) {
        if (!sortedIds.includes(id)) return { status: "ready", gif: null };
        if (isFetching && !byId.has(id)) return { status: "loading" };
        if (error instanceof GiphyRateLimitedError) return { status: "rate-limited" };
        if (error instanceof GiphyOfflineError) return { status: "offline" };
        if (error) return { status: "error" };
        if (isLoading) return { status: "loading" };
        const gif = byId.get(id);
        if (!gif && isPlaceholderData) return { status: "loading" };
        return { status: "ready", gif: gif ?? null };
      },
      reload: () => void refetch(),
    }),
    [sortedIds, error, isLoading, isFetching, isPlaceholderData, byId, refetch],
  );

  return <GiphyLookupContext.Provider value={value}>{children}</GiphyLookupContext.Provider>;
}
