import { describe, expect, it } from "vitest";
import { giphyToken } from "./giphyClient";
import { referencedGiphyIds } from "../utils/markdown";

describe("giphyToken", () => {
  it("writes the title as the alt text", () => {
    expect(giphyToken({ id: "abc123", title: "party time" })).toBe("![party time](giphy:abc123)");
  });

  it("replaces brackets, backslashes and line breaks so the token still parses", () => {
    const token = giphyToken({ id: "abc123", title: "[HD] cat \\ falls\nover]" });
    expect(token).toBe("![HD cat falls over](giphy:abc123)");
    expect(referencedGiphyIds(token)).toEqual(new Set(["abc123"]));
  });
});
