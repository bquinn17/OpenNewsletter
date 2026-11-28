import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render as rtlRender, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ReactElement } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "../../api/client";
import type { components } from "../../types/api";
import { PollWidget } from "./PollWidget";

type S = components["schemas"];

vi.mock("../../api/client", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../../api/client")>();
  return { ...actual, api: { getGroup: vi.fn() } };
});

function member(userId: string, displayName: string): S["GroupResponse"]["members"][number] {
  return {
    userId,
    displayName,
    role: "member",
    avatarColor: "teal",
    avatarUrl: null,
    joinedAt: "2026-01-01T00:00:00Z",
    editionsAnswered: 1,
  };
}

function group(): S["GroupResponse"] {
  return {
    groupId: "g1",
    name: "Trail Crew",
    timezone: "UTC",
    gradient: "grape-sky",
    cycleSettings: { questionsPerCycle: 2, votesPerUserPerCycle: 3, responseWindowDays: 4 },
    notificationSettings: { offsetsHoursBeforeClose: [48, 24], onCycleOpen: true },
    memberCount: 2,
    memberSoftCap: 50,
    createdAt: "2026-01-01T00:00:00Z",
    members: [member("u1", "Ana"), member("u2", "Ben")],
  };
}

function render(ui: ReactElement) {
  const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return rtlRender(<QueryClientProvider client={qc}>{ui}</QueryClientProvider>);
}

beforeEach(() => {
  vi.mocked(api.getGroup).mockResolvedValue(group());
});

function question(
  overrides: Partial<S["PublishedQuestionResponse"]> = {},
): S["PublishedQuestionResponse"] {
  return {
    questionId: "q1",
    kind: "poll",
    prompt: "Which trail should we do next?",
    displayOrder: 0,
    askedBy: null,
    isAnonymous: true,
    isStanding: false,
    anonymousVotes: true,
    options: [
      { optionId: "a", label: "Mt Si", voteCount: 3, voters: [] },
      { optionId: "b", label: "Lake 22", voteCount: 1, voters: [] },
    ],
    ...overrides,
  };
}

describe("PollWidget", () => {
  it("tallies votes as a percentage of the total and pluralizes the vote count", () => {
    render(<PollWidget groupId="g1" question={question()} />);

    expect(screen.getByText("4 votes")).toBeInTheDocument();
    expect(screen.getByText("3 · 75%")).toBeInTheDocument();
    expect(screen.getByText("1 · 25%")).toBeInTheDocument();
  });

  it("singularizes the header for exactly one vote", () => {
    render(
      <PollWidget
        groupId="g1"
        question={question({
          options: [
            { optionId: "a", label: "Mt Si", voteCount: 1, voters: [] },
            { optionId: "b", label: "Lake 22", voteCount: 0, voters: [] },
          ],
        })}
      />,
    );

    expect(screen.getByText("1 vote")).toBeInTheDocument();
  });

  it("highlights the caller's own pick with a 'Your vote' badge, and no one else's", () => {
    render(<PollWidget groupId="g1" question={question({ myVoteOptionId: "b" })} />);

    expect(screen.getAllByText("Your vote")).toHaveLength(1);
  });

  it("doesn't divide by zero when nobody has voted yet", () => {
    render(
      <PollWidget
        groupId="g1"
        question={question({
          options: [
            { optionId: "a", label: "Mt Si", voteCount: 0, voters: [] },
            { optionId: "b", label: "Lake 22", voteCount: 0, voters: [] },
          ],
        })}
      />,
    );

    expect(screen.getByText("0 votes")).toBeInTheDocument();
    expect(screen.getAllByText("0 · 0%")).toHaveLength(2);
  });
  describe("voters", () => {
    const names = ["Ana", "Ben", "Cat", "Dan", "Eve", "Fay", "Gus"];
    function votersQuestion() {
      return question({
        anonymousVotes: false,
        options: [
          {
            optionId: "a",
            label: "Mt Si",
            voteCount: 7,
            // u1 and u2 are current members; the rest have left the group.
            voters: names.map((displayName, i) => ({ userId: `u${i + 1}`, displayName })),
          },
          {
            optionId: "b",
            label: "Lake 22",
            voteCount: 1,
            voters: [{ userId: "u_gone", displayName: "Zed" }],
          },
          { optionId: "c", label: "Nobody's pick", voteCount: 0, voters: [] },
        ],
      });
    }

    it("shows five avatars and a +N chip, and a departed voter keeps the server's name", async () => {
      render(<PollWidget groupId="g1" question={votersQuestion()} />);

      const row = await screen.findByRole("button", {
        name: "7 votes: Ana, Ben, Cat, Dan, Eve, Fay, Gus",
      });
      // Five initials, then the overflow chip.
      expect(within(row).getAllByText(/^[A-Z]$/)).toHaveLength(5);
      expect(within(row).getByText("+2")).toBeInTheDocument();

      // One vote, one voter who is not in the member list: still shown, by initial, greyed out
      // once the member list has loaded.
      const single = screen.getByRole("button", { name: "1 vote: Zed" });
      await waitFor(() => expect(within(single).getByText("Z")).toHaveClass("bg-inkmuted/25"));
      expect(within(single).queryByText(/^\+/)).not.toBeInTheDocument();
    });

    it("renders no row for an option nobody picked", async () => {
      render(<PollWidget groupId="g1" question={votersQuestion()} />);
      await screen.findByRole("button", { name: /^7 votes/ });
      expect(screen.getAllByRole("button")).toHaveLength(2);
    });

    it("opens the full list of names, and closes it", async () => {
      const user = userEvent.setup();
      render(<PollWidget groupId="g1" question={votersQuestion()} />);

      await user.click(await screen.findByRole("button", { name: /^7 votes/ }));
      const dialog = screen.getByRole("dialog", { name: "Votes for Mt Si" });
      for (const name of names) expect(within(dialog).getByText(name)).toBeInTheDocument();
      // u1 and u2 are members; the other five have left.
      expect(within(dialog).getAllByText("Left the group")).toHaveLength(5);

      await user.click(within(dialog).getByRole("button", { name: "Close" }));
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    });

    it("shows only the tallies for an anonymous poll", () => {
      render(
        <PollWidget
          groupId="g1"
          question={question({
            anonymousVotes: true,
            options: [{ optionId: "a", label: "Mt Si", voteCount: 2, voters: [] }],
          })}
        />,
      );
      expect(screen.queryByRole("button")).not.toBeInTheDocument();
      expect(screen.getByText("2 · 100%")).toBeInTheDocument();
    });
  });
});
