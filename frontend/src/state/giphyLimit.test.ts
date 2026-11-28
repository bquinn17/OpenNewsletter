import { afterEach, describe, expect, it, vi } from "vitest";
import {
  formatRetryIn,
  giphyBackoffMs,
  giphyLimitRemainingMs,
  isGiphyRateLimited,
  MAX_BACKOFF_MS,
  useGiphyLimit,
} from "./giphyLimit";

describe("giphyBackoffMs (`docs/design/frontend.md` §18.4)", () => {
  it("waits 10 s, then 30 s, then doubles", () => {
    expect([1, 2, 3, 4, 5, 6].map(giphyBackoffMs)).toEqual([
      10_000, 30_000, 60_000, 120_000, 240_000, 480_000,
    ]);
  });

  it("caps at an hour", () => {
    expect(giphyBackoffMs(9)).toBe(MAX_BACKOFF_MS);
    expect(giphyBackoffMs(50)).toBe(MAX_BACKOFF_MS);
  });
});

describe("giphyLimit", () => {
  afterEach(() => {
    useGiphyLimit.getState().clear();
    vi.useRealTimers();
  });

  it("starts with no pause active", () => {
    expect(isGiphyRateLimited()).toBe(false);
    expect(giphyLimitRemainingMs()).toBe(0);
  });

  it("pauses for 10 s on a first 429, then re-enables without anyone calling clear", () => {
    vi.useFakeTimers();
    useGiphyLimit.getState().markRateLimited();
    expect(isGiphyRateLimited()).toBe(true);
    expect(giphyLimitRemainingMs()).toBe(10_000);

    vi.advanceTimersByTime(10_001);

    expect(isGiphyRateLimited()).toBe(false);
  });

  it("each 429 in a row pauses longer", () => {
    vi.useFakeTimers();
    useGiphyLimit.getState().markRateLimited();
    vi.advanceTimersByTime(10_001);
    useGiphyLimit.getState().markRateLimited();
    expect(giphyLimitRemainingMs()).toBe(30_000);
    vi.advanceTimersByTime(30_001);
    useGiphyLimit.getState().markRateLimited();
    expect(giphyLimitRemainingMs()).toBe(60_000);
  });

  it("a successful call starts the backoff over", () => {
    vi.useFakeTimers();
    useGiphyLimit.getState().markRateLimited();
    useGiphyLimit.getState().markRateLimited();
    vi.advanceTimersByTime(30_001);
    useGiphyLimit.getState().markSucceeded();

    useGiphyLimit.getState().markRateLimited();
    expect(giphyLimitRemainingMs()).toBe(10_000);
  });
});

describe("formatRetryIn", () => {
  it("counts seconds under a minute and minutes above", () => {
    expect(formatRetryIn(10_000)).toBe("10s");
    expect(formatRetryIn(59_000)).toBe("59s");
    expect(formatRetryIn(59_500)).toBe("1 min");
    expect(formatRetryIn(60_001)).toBe("2 min");
    expect(formatRetryIn(120_000)).toBe("2 min");
  });
});
