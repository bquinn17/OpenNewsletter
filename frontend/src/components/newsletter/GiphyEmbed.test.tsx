import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { GiphyEmbed } from "./GiphyEmbed";
import { useGiphyLimit } from "../../state/giphyLimit";

const { giphyLookupEntry, reload } = vi.hoisted(() => ({
  giphyLookupEntry: vi.fn<() => { status: string; gif?: unknown }>(),
  reload: vi.fn(),
}));

vi.mock("../../giphy/GiphyLookupProvider", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../giphy/GiphyLookupProvider")>()),
  useGiphyGif: () => giphyLookupEntry(),
  useGiphyReload: () => reload,
}));

describe("GiphyEmbed", () => {
  afterEach(() => {
    // Unmount before resetting: clearing the store re-renders anything still mounted.
    cleanup();
    vi.useRealTimers();
    useGiphyLimit.getState().clear();
    giphyLookupEntry.mockReset();
    reload.mockReset();
  });

  it("says GIFs are temporarily disabled for the site's GIPHY limit, and counts down to the retry", () => {
    vi.useFakeTimers();
    giphyLookupEntry.mockReturnValue({ status: "rate-limited" });
    useGiphyLimit.getState().markRateLimited();

    render(<GiphyEmbed id="abc123" alt="tent fail" variant="answer" />);

    expect(screen.getByText("tent fail")).toBeInTheDocument();
    expect(screen.getByText("GIFs are temporarily disabled")).toBeInTheDocument();
    expect(screen.getByText(/This site has reached GIPHY's limit/)).toBeInTheDocument();
    expect(screen.getByText("Retrying in 10s…")).toBeInTheDocument();
    expect(screen.queryByRole("button")).not.toBeInTheDocument();

    act(() => {
      vi.advanceTimersByTime(3000);
    });
    expect(screen.getByText("Retrying in 7s…")).toBeInTheDocument();
  });

  it("tells offline apart from any other lookup failure, and both can retry", () => {
    giphyLookupEntry.mockReturnValue({ status: "offline" });
    const { unmount } = render(<GiphyEmbed id="abc123" alt="tent fail" variant="answer" />);
    expect(screen.getByText("GIF unavailable offline.")).toBeInTheDocument();
    unmount();

    giphyLookupEntry.mockReturnValue({ status: "error" });
    render(<GiphyEmbed id="abc123" alt="tent fail" variant="answer" />);
    expect(screen.queryByText("GIF unavailable offline.")).not.toBeInTheDocument();
    expect(screen.getByText("Couldn't load this GIF.")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Retry" }));
    expect(reload).toHaveBeenCalledTimes(1);
  });

  it("shows 'GIF unavailable' for an id GIPHY no longer returns", () => {
    giphyLookupEntry.mockReturnValue({ status: "ready", gif: null });

    render(<GiphyEmbed id="gone" alt="old gif" variant="answer" />);

    expect(screen.getByText("GIF unavailable")).toBeInTheDocument();
  });

  it("renders nothing for a GIF rated above pg-13", () => {
    giphyLookupEntry.mockReturnValue({
      status: "ready",
      gif: {
        id: "r1",
        title: "nope",
        rating: "r",
        width: 10,
        height: 10,
        videoUrl: "/x.mp4",
        stillUrl: "/x-still.gif",
      },
    });

    const { container } = render(<GiphyEmbed id="r1" alt="nope" variant="answer" />);

    expect(container).toBeEmptyDOMElement();
  });
});
