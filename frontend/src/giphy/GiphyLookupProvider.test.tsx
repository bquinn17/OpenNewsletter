import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { GiphyLookupProvider, useGiphyGif } from "./GiphyLookupProvider";
import { GiphyRateLimitedError } from "./giphyClient";
import { useGiphyLimit } from "../state/giphyLimit";

const { getGifsByIds } = vi.hoisted(() => ({ getGifsByIds: vi.fn() }));

// The lookup runs only when the build has a key (§18.5); the test env has none.
vi.mock("../env", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../env")>();
  return { ...actual, env: { ...actual.env, giphyApiKey: "test-key" } };
});

vi.mock("./giphyClient", async (importOriginal) => {
  const actual = await importOriginal<typeof import("./giphyClient")>();
  return { ...actual, getGifsByIds };
});

function Status({ id }: { id: string }) {
  const entry = useGiphyGif(id);
  return <p>{entry.status === "ready" ? `ready:${entry.gif?.title ?? "none"}` : entry.status}</p>;
}

function rateLimited() {
  // The real `getGifsByIds` marks the shared store before throwing on a 429.
  useGiphyLimit.getState().markRateLimited();
  return Promise.reject(new GiphyRateLimitedError());
}

const GIF = {
  id: "abc123",
  title: "party",
  rating: "g",
  width: 10,
  height: 10,
  videoUrl: "/a.mp4",
  stillUrl: "/a.webp",
};

async function flush() {
  await act(async () => {
    for (let i = 0; i < 5; i++) {
      vi.advanceTimersByTime(0);
      await Promise.resolve();
    }
  });
}

describe("GiphyLookupProvider rate limiting (`docs/design/frontend.md` §18.4)", () => {
  afterEach(() => {
    cleanup();
    vi.useRealTimers();
    useGiphyLimit.getState().clear();
    getGifsByIds.mockReset();
  });

  it("retries the page's lookup when each pause ends: 10 s, then 30 s", async () => {
    vi.useFakeTimers();
    getGifsByIds
      .mockImplementationOnce(rateLimited)
      .mockImplementationOnce(rateLimited)
      .mockResolvedValueOnce([GIF]);
    const client = new QueryClient();
    render(
      <QueryClientProvider client={client}>
        <GiphyLookupProvider ids={["abc123"]}>
          <Status id="abc123" />
        </GiphyLookupProvider>
      </QueryClientProvider>,
    );

    await flush();
    expect(screen.getByText("rate-limited")).toBeInTheDocument();
    expect(getGifsByIds).toHaveBeenCalledTimes(1);

    // Just short of the first 10 s pause: nothing sent yet.
    await act(async () => {
      vi.advanceTimersByTime(9_000);
    });
    expect(getGifsByIds).toHaveBeenCalledTimes(1);

    await act(async () => {
      vi.advanceTimersByTime(1_100);
    });
    await flush();
    expect(getGifsByIds).toHaveBeenCalledTimes(2);
    expect(screen.getByText("rate-limited")).toBeInTheDocument();

    // The second 429 in a row pauses for 30 s.
    await act(async () => {
      vi.advanceTimersByTime(29_000);
    });
    expect(getGifsByIds).toHaveBeenCalledTimes(2);

    await act(async () => {
      vi.advanceTimersByTime(1_100);
    });
    await flush();
    expect(getGifsByIds).toHaveBeenCalledTimes(3);
    expect(screen.getByText("ready:party")).toBeInTheDocument();
  });
});
