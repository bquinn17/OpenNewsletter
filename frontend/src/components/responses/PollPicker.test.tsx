import { render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { components } from "../../types/api";
import { PollPicker } from "./PollPicker";

function question(
  overrides: Partial<components["schemas"]["OpenQuestionResponse"]> = {},
): components["schemas"]["OpenQuestionResponse"] {
  return {
    questionId: "q1",
    kind: "poll",
    prompt: "Which trail next?",
    displayOrder: 0,
    askedBy: null,
    isAnonymous: true,
    isStanding: false,
    pollOptions: [
      { optionId: "a", label: "Mt Si" },
      { optionId: "b", label: "Lake 22" },
    ],
    myResponse: null,
    ...overrides,
  };
}

function renderPicker(q: components["schemas"]["OpenQuestionResponse"]) {
  render(<PollPicker question={q} selected={null} disabled={false} onSelect={vi.fn()} />);
}

describe("PollPicker", () => {
  it("promises names once the edition publishes when votes aren't anonymous", () => {
    renderPicker(question({ anonymousVotes: false }));
    expect(
      screen.getByText("Votes are shown with names once the edition publishes."),
    ).toBeInTheDocument();
  });

  it("says only the totals are shown for an anonymous poll", () => {
    renderPicker(question({ anonymousVotes: true }));
    expect(screen.getByText("Anonymous poll: only the totals are shown.")).toBeInTheDocument();
  });

  it("treats a missing flag as anonymous", () => {
    renderPicker(question());
    expect(screen.getByText("Anonymous poll: only the totals are shown.")).toBeInTheDocument();
  });
});
