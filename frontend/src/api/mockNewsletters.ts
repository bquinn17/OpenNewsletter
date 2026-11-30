import type { components } from "../types/api";
import {
  CALLER_ID,
  NO_MOCK_ROUTE,
  OPEN_CYCLE_ID,
  PUBLISHED_CYCLE_ID,
  PUBLISHED_CYCLE_ID_2,
  fail,
  newsletters,
  type MockRequest,
} from "./mockShared";
import standingQuestionPrompt from "../../../shared/standing-question.txt?raw";

type S = components["schemas"];
type AskedBy = S["AskedBy"];
type OpenQuestion = S["OpenQuestionResponse"];
type PublishedQuestion = S["PublishedQuestionResponse"];
type PublishedAnswer = S["PublishedAnswerResponse"];
type MyResponseSummary = S["MyResponseSummary"];
type ResponseDto = S["ResponseDto"];
type SaveResponseRequest = S["SaveResponseRequest"];

const SAM: AskedBy = { userId: "u_sam", displayName: "Sam", avatarColor: "red", avatarUrl: null };
const TARA: AskedBy = {
  userId: "u_m_tara",
  displayName: "Tara",
  avatarColor: "orange",
  avatarUrl: null,
};

// ---- §6.2 open-cycle question banks (metadata only; `myResponse` is looked
// up live from the `responses` store below so a PUT is reflected on the next
// GET). ----

/** The standing question's prompt, from the same file the backend reads (`docs/design/lifecycle.md` §14). */
const STANDING_PROMPT = standingQuestionPrompt.trim();

export type OpenQuestionSeed = Omit<OpenQuestion, "myResponse">;

export const OPEN_QUESTIONS: Record<string, OpenQuestionSeed[]> = {
  g_trail: [
    {
      questionId: "q_trail_hike",
      kind: "text",
      prompt: "What's your favorite hike of the year?",
      displayOrder: 0,
      askedBy: SAM,
      isAnonymous: false,
      isStanding: false,
    },
    {
      questionId: "q_trail_photo",
      kind: "text",
      prompt: "📷 Photo Wall — share a shot from this month",
      displayOrder: 1,
      askedBy: null,
      isAnonymous: false,
      isStanding: false,
    },
    {
      questionId: "q_trail_poll",
      kind: "poll",
      prompt: "Which trail should we do next?",
      displayOrder: 2,
      askedBy: null,
      isAnonymous: true,
      isStanding: false,
      anonymousVotes: false,
      pollOptions: [
        { optionId: "opt_misi", label: "Mt Si" },
        { optionId: "opt_lake22", label: "Lake 22" },
        { optionId: "opt_rattlesnake", label: "Rattlesnake Ledge" },
      ],
    },
    {
      questionId: "q_trail_checkout",
      kind: "text",
      prompt: "👀 Check It Out — recommend something",
      displayOrder: 3,
      askedBy: null,
      isAnonymous: false,
      isStanding: false,
    },
    {
      questionId: "q_trail_mind",
      kind: "text",
      prompt: STANDING_PROMPT,
      displayOrder: 4,
      askedBy: null,
      isAnonymous: false,
      isStanding: true,
    },
  ],
  g_meeple: [
    {
      questionId: "q_meeple_surprise",
      kind: "text",
      prompt: "What board game surprised you this month?",
      displayOrder: 0,
      askedBy: TARA,
      isAnonymous: false,
      isStanding: false,
    },
    {
      questionId: "q_meeple_poll",
      kind: "poll",
      prompt: "Pick next game night's theme",
      displayOrder: 1,
      askedBy: null,
      isAnonymous: true,
      isStanding: false,
      anonymousVotes: true,
      pollOptions: [
        { optionId: "opt_coop", label: "Co-op" },
        { optionId: "opt_party", label: "Party games" },
        { optionId: "opt_strategy", label: "Strategy" },
      ],
    },
    {
      questionId: "q_meeple_mvp",
      kind: "text",
      prompt: "Who was this month's MVP player?",
      displayOrder: 2,
      askedBy: null,
      isAnonymous: false,
      isStanding: false,
    },
    {
      questionId: "q_meeple_checkout",
      kind: "text",
      prompt: "👀 Check It Out — a game you're eyeing",
      displayOrder: 3,
      askedBy: null,
      isAnonymous: false,
      isStanding: false,
    },
    {
      questionId: "q_meeple_mind",
      kind: "text",
      prompt: STANDING_PROMPT,
      displayOrder: 4,
      askedBy: null,
      isAnonymous: false,
      isStanding: true,
    },
  ],
};

// ---- §7 response store. Seeded with each group's initial drafts/publishes
// (kept consistent with `newsletters[groupId]`'s `myDraftCount`/
// `myPublishedCount`/`myAnsweredCount`), then mutated by `PUT .../my-response`. ----

const responses = new Map<string, ResponseDto>();
let nextResponseId = 1;

function responseKey(groupId: string, cycleId: string, questionId: string): string {
  return `${groupId}|${cycleId}|${questionId}`;
}

function seedResponse(
  groupId: string,
  cycleId: string,
  questionId: string,
  partial: Omit<ResponseDto, "responseId" | "userId" | "groupId" | "cycleId" | "questionId">,
): void {
  responses.set(responseKey(groupId, cycleId, questionId), {
    responseId: `r_${nextResponseId++}`,
    userId: CALLER_ID,
    groupId,
    cycleId,
    questionId,
    ...partial,
  });
}

seedResponse("g_trail", OPEN_CYCLE_ID, "q_trail_hike", {
  kind: "text",
  status: "published",
  body: "Mailbox Peak kicked my butt but the view at the top was unreal.",
  imageMediaIds: [],
  updatedAt: new Date(Date.now() - 24 * 60 * 60_000).toISOString(),
  publishedAt: new Date(Date.now() - 24 * 60 * 60_000).toISOString(),
});
seedResponse("g_trail", OPEN_CYCLE_ID, "q_trail_photo", {
  kind: "text",
  status: "draft",
  body: "Still picking my favorite shot from the ridge walk...",
  imageMediaIds: [],
  updatedAt: new Date(Date.now() - 12 * 60 * 60_000).toISOString(),
  publishedAt: null,
});
seedResponse("g_meeple", OPEN_CYCLE_ID, "q_meeple_surprise", {
  kind: "text",
  status: "draft",
  body: "Wingspan, surprisingly — didn't expect to love the engine building.",
  imageMediaIds: [],
  updatedAt: new Date(Date.now() - 10 * 60 * 60_000).toISOString(),
  publishedAt: null,
});
seedResponse("g_meeple", OPEN_CYCLE_ID, "q_meeple_mvp", {
  kind: "text",
  status: "draft",
  body: "Tara, obviously. She swept us in Wavelength.",
  imageMediaIds: [],
  updatedAt: new Date(Date.now() - 9 * 60 * 60_000).toISOString(),
  publishedAt: null,
});

function toMyResponseSummary(dto: ResponseDto): MyResponseSummary {
  return {
    responseId: dto.responseId,
    status: dto.status,
    body: dto.body,
    imageMediaIds: dto.imageMediaIds,
    pollOptionId: dto.pollOptionId,
    updatedAt: dto.updatedAt,
    publishedAt: dto.publishedAt,
  };
}

function hydrateOpenQuestions(groupId: string, cycleId: string): OpenQuestion[] {
  const seeds = OPEN_QUESTIONS[groupId] ?? [];
  return seeds.map((seed) => {
    const saved = responses.get(responseKey(groupId, cycleId, seed.questionId));
    return { ...seed, myResponse: saved ? toMyResponseSummary(saved) : null };
  });
}

// ---- §5.2 published-cycle fixtures. Static — nothing writes to a published
// cycle (`PUT` always refuses once a cycle leaves `open`). ----

/**
 * A sample photo shipped with the site, in `public/demo-media/` (credited in its `CREDITS.txt`).
 * Absolute, like a presigned URL, which `mediaCacheKey` parses.
 */
function sampleImage(
  imageId: string,
  fileName: string,
  width: number,
  height: number,
): S["PublishedImageResponse"] {
  const url = new URL(`${import.meta.env.BASE_URL}demo-media/${fileName}`, window.location.origin)
    .href;
  return { imageId, displayUrl: url, thumbUrl: url, width, height };
}

const RICH_PUBLISHED_QUESTIONS: PublishedQuestion[] = [
  {
    questionId: "q_trail_hike",
    kind: "text",
    prompt: "What's your favorite hike of the year?",
    displayOrder: 0,
    askedBy: SAM,
    isAnonymous: false,
    isStanding: false,
    answers: [
      {
        responseId: "pub_r1",
        userId: "u_sam",
        displayName: "Sam",
        body:
          "Can't beat the **ridge walk at sunset** — golden light the whole way down.\n\n" +
          "![Golden light on a ridgeline at sunset](image:img_pub_ridge)",
        images: [sampleImage("img_pub_ridge", "ridge-sunset.jpg", 1200, 797)],
        publishedAt: new Date(Date.now() - 28 * 24 * 60 * 60_000 + 1000).toISOString(),
        // Seeded for M10 (`docs/design/engagement.md` §1) — one edited, one soft-deleted,
        // so VITE_USE_MOCKS=true demonstrates both without any manual steps.
        comments: [
          {
            commentId: "cmt_seed_1",
            authorUserId: CALLER_ID,
            displayName: "Quinn",
            body: "Same — the switchbacks are brutal.",
            image: null,
            createdAt: new Date(Date.now() - 27 * 24 * 60 * 60_000).toISOString(),
            editedAt: new Date(Date.now() - 27 * 24 * 60 * 60_000 + 60_000).toISOString(),
            deletedAt: null,
          },
          {
            commentId: "cmt_seed_2",
            authorUserId: "u_alex",
            displayName: "Alex",
            body: "",
            image: null,
            createdAt: new Date(Date.now() - 26 * 24 * 60 * 60_000).toISOString(),
            editedAt: null,
            deletedAt: new Date(Date.now() - 25 * 24 * 60 * 60_000).toISOString(),
          },
        ],
        reactionGroups: [{ emoji: "🔥", count: 2, reactedByMe: false }],
      },
      {
        responseId: "pub_r2",
        userId: CALLER_ID,
        displayName: "Quinn",
        body:
          "Mailbox Peak nearly killed me but so worth it.\n\n" +
          "![The signed mailbox on the summit of Mailbox Peak](image:img_pub_hike)",
        images: [sampleImage("img_pub_hike", "mailbox-peak.jpg", 1200, 796)],
        publishedAt: new Date(Date.now() - 28 * 24 * 60 * 60_000 + 2000).toISOString(),
        comments: [],
        reactionGroups: [],
      },
    ],
  },
  {
    questionId: "q_trail_photo",
    kind: "text",
    prompt: "📷 Photo Wall — share a shot from this month",
    displayOrder: 1,
    askedBy: null,
    isAnonymous: false,
    isStanding: false,
    answers: [
      {
        responseId: "pub_r3",
        userId: CALLER_ID,
        displayName: "Quinn",
        body: "From the summit.",
        images: [sampleImage("img_pub_photo1", "summit.jpg", 1200, 799)],
        publishedAt: new Date(Date.now() - 28 * 24 * 60 * 60_000 + 3000).toISOString(),
        comments: [],
        reactionGroups: [],
      },
    ],
  },
  {
    questionId: "q_trail_poll",
    kind: "poll",
    prompt: "Which trail should we do next?",
    displayOrder: 2,
    askedBy: null,
    isAnonymous: true,
    isStanding: false,
    anonymousVotes: false,
    // Dev and Jo have left the group, so they're not in its member list but still show.
    options: [
      {
        optionId: "opt_misi",
        label: "Mt Si",
        voteCount: 3,
        voters: [
          { userId: "u_ex_dev", displayName: "Dev" },
          { userId: CALLER_ID, displayName: "Quinn" },
          { userId: "u_sam", displayName: "Sam" },
        ],
      },
      {
        optionId: "opt_lake22",
        label: "Lake 22",
        voteCount: 1,
        voters: [{ userId: "u_ex_jo", displayName: "Jo" }],
      },
      { optionId: "opt_rattlesnake", label: "Rattlesnake Ledge", voteCount: 0, voters: [] },
    ],
    myVoteOptionId: "opt_misi",
  },
  {
    questionId: "q_trail_checkout",
    kind: "text",
    prompt: "👀 Check It Out — recommend something",
    displayOrder: 3,
    askedBy: null,
    isAnonymous: false,
    isStanding: false,
    answers: [
      {
        responseId: "pub_r5",
        userId: "u_sam",
        displayName: "Sam",
        body: "A podcast about long-distance trail running.",
        images: [],
        publishedAt: new Date(Date.now() - 28 * 24 * 60 * 60_000 + 5000).toISOString(),
        comments: [],
        reactionGroups: [],
      },
    ],
  },
  {
    questionId: "q_trail_mind",
    kind: "text",
    prompt: STANDING_PROMPT,
    displayOrder: 4,
    askedBy: null,
    isAnonymous: false,
    isStanding: true,
    answers: [
      {
        responseId: "pub_r4",
        userId: CALLER_ID,
        displayName: "Quinn",
        // Seeded with a GIF token (`docs/design/frontend.md` §18.3/§17) — the mock GIPHY client
        // resolves `demoparty` to a GIF served from `public/demo-media/`, no GIPHY call involved.
        body: "Planning next year's trip already.\n\n![party](giphy:demoparty)",
        images: [],
        publishedAt: new Date(Date.now() - 28 * 24 * 60 * 60_000 + 4000).toISOString(),
        comments: [],
        reactionGroups: [],
      },
    ],
  },
];

function simplePublishedQuestions(
  groupId: string,
  publishedAtIso: string,
  otherMember: AskedBy | null,
): PublishedQuestion[] {
  const other = otherMember
    ? [
        {
          responseId: `pub_${groupId}_other`,
          userId: otherMember.userId,
          displayName: otherMember.displayName,
          body: "Loved this one — great question.",
          images: [],
          publishedAt: publishedAtIso,
          comments: [],
          reactionGroups: [],
        },
      ]
    : [];
  return [
    {
      questionId: `q_${groupId}_archive_1`,
      kind: "text",
      prompt: "What made you laugh this month?",
      displayOrder: 0,
      askedBy: null,
      isAnonymous: false,
      isStanding: false,
      answers: [
        {
          responseId: `pub_${groupId}_mine`,
          userId: CALLER_ID,
          displayName: "Quinn",
          body: "Too many inside jokes to pick just one.",
          images: [],
          publishedAt: publishedAtIso,
          comments: [],
          reactionGroups: [],
        },
        ...other,
      ],
    },
    {
      questionId: `q_${groupId}_archive_poll`,
      kind: "poll",
      prompt: "Best moment of the month?",
      displayOrder: 1,
      askedBy: null,
      isAnonymous: true,
      isStanding: false,
      anonymousVotes: true,
      options: [
        { optionId: "opt_a", label: "The comeback", voteCount: 2, voters: [] },
        { optionId: "opt_b", label: "The group photo", voteCount: 1, voters: [] },
      ],
      myVoteOptionId: "opt_a",
    },
    {
      questionId: `q_${groupId}_archive_mind`,
      kind: "text",
      prompt: STANDING_PROMPT,
      displayOrder: 2,
      askedBy: null,
      isAnonymous: false,
      isStanding: true,
      answers: [
        {
          responseId: `pub_${groupId}_mind`,
          userId: CALLER_ID,
          displayName: "Quinn",
          body: "Mostly just catching up on sleep.",
          images: [],
          publishedAt: publishedAtIso,
          comments: [],
          reactionGroups: [],
        },
      ],
    },
  ];
}

export const PUBLISHED_QUESTIONS: Record<string, PublishedQuestion[]> = {
  [`g_trail|${PUBLISHED_CYCLE_ID}`]: RICH_PUBLISHED_QUESTIONS,
  [`g_trail|${PUBLISHED_CYCLE_ID_2}`]: simplePublishedQuestions(
    "g_trail",
    new Date(Date.now() - 58 * 24 * 60 * 60_000 + 1000).toISOString(),
    SAM,
  ),
  [`g_game|${PUBLISHED_CYCLE_ID}`]: simplePublishedQuestions(
    "g_game",
    new Date(Date.now() - 28 * 24 * 60 * 60_000 + 1000).toISOString(),
    null,
  ),
  [`g_meeple|${PUBLISHED_CYCLE_ID}`]: simplePublishedQuestions(
    "g_meeple",
    new Date(Date.now() - 29 * 24 * 60 * 60_000 + 1000).toISOString(),
    TARA,
  ),
};

// ---- route handlers ----

function findSummary(groupId: string, cycleId: string): S["NewsletterSummary"] | undefined {
  return newsletters[groupId]?.find((n) => n.cycleId === cycleId);
}

/**
 * The live `PublishedAnswerResponse` object backing one published text
 * answer — a direct reference, not a copy, so `mockEngagement.ts` can mutate
 * its `comments`/`reactionGroups` in place and have the next `GET` newsletter
 * pick up the change without a second source of truth.
 */
export function findPublishedAnswer(
  groupId: string,
  cycleId: string,
  questionId: string,
  responseId: string,
): PublishedAnswer | undefined {
  const questions = PUBLISHED_QUESTIONS[`${groupId}|${cycleId}`] ?? [];
  const question = questions.find((q) => q.questionId === questionId && q.kind === "text");
  return question?.answers?.find((a) => a.responseId === responseId);
}

function handleGetDetail(groupId: string, cycleId: string): S["NewsletterDetailResponse"] {
  if (!newsletters[groupId]) fail(403, "FORBIDDEN", `not a member of ${groupId}`);
  const summary = findSummary(groupId, cycleId);
  if (!summary) fail(404, "NOT_FOUND", `cycle ${cycleId} not found for group ${groupId}`);

  if (summary.status === "voting") return { status: "voting", candidates: [] };

  if (summary.status === "open") {
    return {
      status: "open",
      cycleId,
      responseOpenAt: summary.responseOpenAt,
      responseCloseAt: summary.responseCloseAt,
      questions: hydrateOpenQuestions(groupId, cycleId),
    };
  }

  if (summary.status === "published") {
    const questions = PUBLISHED_QUESTIONS[`${groupId}|${cycleId}`] ?? [];
    return {
      status: "published",
      cycleId,
      responseCloseAt: summary.responseCloseAt,
      publishedAt: summary.publishedAt ?? summary.responseCloseAt,
      questions,
    };
  }

  fail(410, "ARCHIVED", `cycle ${cycleId} has been archived`);
}

function adjustSummaryCounts(
  groupId: string,
  cycleId: string,
  delta: { draft: number; published: number; answered: number },
): void {
  const summary = findSummary(groupId, cycleId);
  if (!summary) return;
  summary.myDraftCount = Math.max(0, summary.myDraftCount + delta.draft);
  summary.myPublishedCount = Math.max(0, summary.myPublishedCount + delta.published);
  summary.myAnsweredCount = Math.max(0, summary.myAnsweredCount + delta.answered);
}

/** The backend's `Response::is_non_empty`, which `myAnsweredCount` counts. */
function isNonEmpty(response: ResponseDto | undefined): boolean {
  if (!response) return false;
  if (response.kind === "poll") return !!response.pollOptionId;
  return (response.body?.trim().length ?? 0) > 0 || response.imageMediaIds.length > 0;
}

function handlePutMyResponse(
  groupId: string,
  cycleId: string,
  questionId: string,
  body: unknown,
): ResponseDto {
  if (!newsletters[groupId]) fail(403, "FORBIDDEN", `not a member of ${groupId}`);
  const summary = findSummary(groupId, cycleId);
  if (!summary) fail(404, "NOT_FOUND", `cycle ${cycleId} not found`);

  const now = Date.now();
  const stillOpen = summary.status === "open" && now < new Date(summary.responseCloseAt).getTime();
  if (!stillOpen) fail(409, "CYCLE_NOT_OPEN", `cycle ${cycleId} is not open for responses`);

  const seed = (OPEN_QUESTIONS[groupId] ?? []).find((q) => q.questionId === questionId);
  if (!seed) fail(404, "NOT_FOUND", `question ${questionId} not found in cycle ${cycleId}`);

  // Trusted internal shape — the only caller is our own typed `api.saveMyResponse`.
  const request = body as SaveResponseRequest;
  if (request.kind !== seed.kind) {
    fail(422, "VALIDATION_FAILED", `question ${questionId} expects kind ${seed.kind}`);
  }

  const key = responseKey(groupId, cycleId, questionId);
  const existing = responses.get(key);
  const wasPublished = existing?.status === "published";
  const nowPublishing = request.publish || wasPublished;
  const nowIso = new Date(now).toISOString();

  const dto: ResponseDto = {
    responseId: existing?.responseId ?? `r_${nextResponseId++}`,
    userId: CALLER_ID,
    groupId,
    cycleId,
    questionId,
    kind: request.kind,
    status: nowPublishing ? "published" : "draft",
    body: request.kind === "text" ? request.body : undefined,
    pollOptionId: request.kind === "poll" ? request.pollOptionId : undefined,
    imageMediaIds: request.kind === "text" ? [...new Set(request.imageMediaIds)].slice(0, 10) : [],
    updatedAt: nowIso,
    publishedAt: wasPublished ? existing.publishedAt : request.publish ? nowIso : null,
  };
  responses.set(key, dto);

  const answered = Number(isNonEmpty(dto)) - Number(isNonEmpty(existing));
  if (!existing) {
    adjustSummaryCounts(groupId, cycleId, {
      draft: dto.status === "draft" ? 1 : 0,
      published: dto.status === "published" ? 1 : 0,
      answered,
    });
  } else if (!wasPublished && dto.status === "published") {
    adjustSummaryCounts(groupId, cycleId, { draft: -1, published: 1, answered });
  } else {
    adjustSummaryCounts(groupId, cycleId, { draft: 0, published: 0, answered });
  }

  return dto;
}

/** Mock routes for newsletter detail and saving the caller's `my-response`. */
export function mockNewsletterRoute(request: MockRequest): unknown {
  const { method, segments, body } = request;
  if (segments[0] !== "groups" || segments[2] !== "newsletters") return NO_MOCK_ROUTE;

  const groupId = decodeURIComponent(segments[1]!);
  const cycleId = decodeURIComponent(segments[3]!);

  if (method === "GET" && segments.length === 4) {
    return handleGetDetail(groupId, cycleId);
  }
  if (
    method === "PUT" &&
    segments.length === 7 &&
    segments[4] === "questions" &&
    segments[6] === "my-response"
  ) {
    return handlePutMyResponse(groupId, cycleId, decodeURIComponent(segments[5]!), body);
  }

  return NO_MOCK_ROUTE;
}
