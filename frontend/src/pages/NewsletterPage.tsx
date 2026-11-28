import { Link, Navigate, useParams } from "react-router-dom";
import { useState } from "react";
import { ApiError } from "../api/client";
import { useCycleCadence, useMembership, useNewsletter, useNewsletters } from "../api/queries";
import { PageHeader } from "../components/layout/PageHeader";
import { PageErrorState } from "../components/layout/PageErrorState";
import { Pill } from "../components/ui/Pill";
import { AnswerCard } from "../components/newsletter/AnswerCard";
import { CompletionCelebration } from "../components/newsletter/CompletionCelebration";
import { PollWidget } from "../components/newsletter/PollWidget";
import { QuestionPrompt } from "../components/newsletter/QuestionPrompt";
import { GiphyLookupProvider } from "../giphy/GiphyLookupProvider";
import { cadenceNoun, editionLabel, formatInZone, shortCountdown } from "../utils/dates";
import { referencedGiphyIds, stripMediaTokens } from "../utils/markdown";
import { allQuestionsAnswered, isQuestionAnswered } from "../utils/responseProgress";
import type { components } from "../types/api";

type S = components["schemas"];
type OpenDetail = Extract<S["NewsletterDetailResponse"], { status: "open" }>;
type PublishedDetail = Extract<S["NewsletterDetailResponse"], { status: "published" }>;

const PREVIEW_MAX_CHARS = 140;

function draftPreview(question: S["OpenQuestionResponse"]): string | null {
  const myResponse = question.myResponse;
  if (!myResponse) return null;
  if (question.kind === "poll") {
    const option = question.pollOptions?.find((o) => o.optionId === myResponse.pollOptionId);
    return option ? option.label : null;
  }
  if (!myResponse.body) return null;
  const stripped = stripMediaTokens(myResponse.body);
  if (!stripped) return null;
  return stripped.length > PREVIEW_MAX_CHARS
    ? `${stripped.slice(0, PREVIEW_MAX_CHARS).trimEnd()}…`
    : stripped;
}

/** Every `giphy:` id across a published edition's answers and comments, for one batched lookup (`docs/design/frontend.md` §18.3). */
function pageGiphyIds(questions: S["PublishedQuestionResponse"][]): string[] {
  const ids = new Set<string>();
  for (const q of questions) {
    if (q.kind !== "text") continue;
    for (const answer of q.answers ?? []) {
      for (const id of referencedGiphyIds(answer.body ?? "")) ids.add(id);
      for (const comment of answer.comments) {
        for (const id of referencedGiphyIds(comment.body)) ids.add(id);
      }
    }
  }
  return [...ids];
}

// Every non-empty answer publishes at close, so a row says whether there's an answer, not
// whether it's published (`docs/design/frontend.md` §7.2).
function statusLabel(question: S["OpenQuestionResponse"]): "Not started" | "Answered" {
  return isQuestionAnswered(question) ? "Answered" : "Not started";
}

export function NewsletterPage() {
  const { groupId = "", cycleId = "" } = useParams();
  const { data, isLoading, isError, error, refetch } = useNewsletter(groupId, cycleId);
  const membership = useMembership(groupId);
  const timezone = membership?.timezone ?? "UTC";
  const cadence = useCycleCadence();

  if (isLoading || !cadence) return <LoadingShell />;
  const { frequency } = cadence;

  if (isError) {
    if (error instanceof ApiError && error.status === 410) {
      return <ArchivedState groupId={groupId} />;
    }
    if (error instanceof ApiError && error.status === 404) {
      return <NotFoundState groupId={groupId} />;
    }
    return (
      <PageErrorState
        title="Edition"
        back="/"
        message={error instanceof Error ? error.message : "Couldn't load this edition."}
        onRetry={() => refetch()}
      />
    );
  }

  if (!data) return null;

  if (data.status === "voting") return <Navigate to={`/g/${groupId}/upcoming`} replace />;

  if (data.status === "open") {
    return (
      <OpenLayout
        data={data}
        groupId={groupId}
        groupName={membership?.groupName ?? ""}
        timezone={timezone}
        frequency={frequency}
      />
    );
  }

  return (
    <PublishedLayout
      data={data}
      groupId={groupId}
      groupName={membership?.groupName ?? ""}
      timezone={timezone}
      frequency={frequency}
    />
  );
}

function LoadingShell() {
  return (
    <div className="pb-12">
      <PageHeader title="Loading…" eyebrow="Edition" back="/" />
      <div className="space-y-3 px-5 pt-6">
        {[0, 1, 2].map((i) => (
          <div key={i} className="h-32 animate-pulse rounded-3xl border border-line bg-white" />
        ))}
      </div>
    </div>
  );
}

function NotFoundState({ groupId }: { groupId: string }) {
  return (
    <div className="pb-12">
      <PageHeader title="Edition" eyebrow="Not found" back={`/g/${groupId}`} />
      <div className="px-5 pt-8 text-center">
        <div className="mb-3 text-5xl">🔍</div>
        <p className="font-semibold text-ink">This edition doesn&apos;t exist.</p>
      </div>
    </div>
  );
}

function ArchivedState({ groupId }: { groupId: string }) {
  return (
    <div className="pb-12">
      <PageHeader title="Edition" eyebrow="Archived" back={`/g/${groupId}`} />
      <div className="px-5 pt-8 text-center">
        <div className="mb-3 text-5xl">🗄️</div>
        <p className="font-semibold text-ink">This edition has been archived.</p>
      </div>
    </div>
  );
}

function OpenLayout({
  data,
  groupId,
  groupName,
  timezone,
  frequency,
}: {
  data: OpenDetail;
  groupId: string;
  groupName: string;
  timezone: string;
  frequency: S["CycleCadence"]["frequency"];
}) {
  const sorted = [...data.questions].sort((a, b) => a.displayOrder - b.displayOrder);
  const totalQs = sorted.length;
  const answeredCount = sorted.filter(isQuestionAnswered).length;
  const { title } = editionLabel(data, timezone, frequency);

  return (
    <div className="pb-12">
      <CompletionCelebration
        groupId={groupId}
        cycleId={data.cycleId}
        allAnswered={allQuestionsAnswered(sorted)}
        responseCloseAt={data.responseCloseAt}
        timezone={timezone}
      />
      <PageHeader
        eyebrow={`${groupName} · editions`}
        title={title}
        back="/"
        rightSlot={<Pill tone="coral">{shortCountdown(data.responseCloseAt)}</Pill>}
        phase="open"
      />

      <div className="px-5 pt-5">
        <div className="rounded-3xl border border-coral/40 bg-coral/10 p-4">
          <div className="text-xs font-bold uppercase tracking-widest text-coral">
            Open for responses
          </div>
          <div className="mt-1 font-semibold">
            Closes {formatInZone(data.responseCloseAt, timezone)}
          </div>
          <div className="mb-1.5 mt-3 flex items-center justify-between text-xs text-inkmuted">
            <span>Your progress</span>
            <span>
              You&apos;ve answered {answeredCount} of {totalQs}
            </span>
          </div>
          <div className="flex gap-1.5">
            {sorted.map((q) => {
              const tone = isQuestionAnswered(q) ? "bg-coral" : "bg-coral/15";
              return <div key={q.questionId} className={`h-2 flex-1 rounded-full ${tone}`} />;
            })}
          </div>
        </div>
      </div>

      <div className="mt-5 space-y-3 px-5">
        {sorted.map((q) => (
          <QuestionRow key={q.questionId} q={q} groupId={groupId} cycleId={data.cycleId} />
        ))}
      </div>
    </div>
  );
}

function QuestionRow({
  q,
  groupId,
  cycleId,
}: {
  q: S["OpenQuestionResponse"];
  groupId: string;
  cycleId: string;
}) {
  const status = statusLabel(q);
  const preview = draftPreview(q);
  const meta =
    status === "Answered"
      ? { iconBg: "bg-mint/15 text-mint", icon: "✓" }
      : { iconBg: "bg-cream text-inkmuted", icon: "○" };

  return (
    <Link
      to={`/g/${groupId}/n/${cycleId}/respond/${q.questionId}`}
      className="flex w-full items-start gap-4 rounded-3xl border border-line bg-white p-5 text-left shadow-soft"
    >
      <div
        className={`h-9 w-9 rounded-2xl ${meta.iconBg} grid flex-shrink-0 place-items-center font-bold`}
      >
        {meta.icon}
      </div>
      <div className="min-w-0 flex-1">
        <div className="text-xs font-bold uppercase tracking-widest text-coral">{status}</div>
        <QuestionPrompt
          prompt={q.prompt}
          kind={q.kind}
          askedBy={q.askedBy}
          isAnonymous={q.isAnonymous}
          isStanding={q.isStanding}
          className="mt-0.5"
        />
        {preview && <div className="mt-1 text-sm text-inkmuted">{preview}</div>}
      </div>
      <span className="text-grape">→</span>
    </Link>
  );
}

function PublishedLayout({
  data,
  groupId,
  groupName,
  timezone,
  frequency,
}: {
  data: PublishedDetail;
  groupId: string;
  groupName: string;
  timezone: string;
  frequency: S["CycleCadence"]["frequency"];
}) {
  const { data: newsletters } = useNewsletters(groupId);
  const summary = newsletters?.items.find((n) => n.cycleId === data.cycleId);
  // The published payload carries no `responseOpenAt` (`docs/design/frontend.md`
  // §7.2), so the monthly label falls back to the cycle's `NewsletterSummary`,
  // then to `publishedAt`. Weekly ignores `responseOpenAt` entirely and labels
  // by `publishedAt` directly.
  const { title, short } = editionLabel(
    {
      responseOpenAt: summary?.responseOpenAt ?? data.publishedAt,
      responseCloseAt: data.responseCloseAt,
      publishedAt: data.publishedAt,
    },
    timezone,
    frequency,
  );
  const sorted = [...data.questions].sort((a, b) => a.displayOrder - b.displayOrder);
  const [collapsed, setCollapsed] = useState<Record<string, boolean>>({});
  // Client-derived display data (`docs/design/frontend.md` §14a) — the
  // server never sends a total, so sum every answer's reaction groups here.
  const reactionTotal = sorted.reduce(
    (sum, q) =>
      sum +
      (q.kind === "text" ? (q.answers ?? []) : []).reduce(
        (qSum, a) => qSum + a.reactionGroups.reduce((aSum, g) => aSum + g.count, 0),
        0,
      ),
    0,
  );

  return (
    <GiphyLookupProvider ids={pageGiphyIds(sorted)}>
      <div className="pb-12">
        <PageHeader
          eyebrow={`${groupName} · editions`}
          title={title}
          back="/"
          rightSlot={<Pill tone="ink">Published</Pill>}
          phase="published"
        />

        <div className="flex items-center justify-between px-5 pt-5 text-sm text-inkmuted">
          <span>Published {formatInZone(data.publishedAt, timezone)}</span>
          {reactionTotal > 0 && (
            <span>
              {reactionTotal} reaction{reactionTotal === 1 ? "" : "s"}
            </span>
          )}
        </div>

        <div className="px-5 pt-2">
          <Link
            to="/?tab=leaderboard"
            className="inline-flex items-center gap-1 text-sm font-semibold text-grape"
          >
            🏆 Group leaderboard
          </Link>
        </div>

        {sorted.map((q) => {
          const isExpanded = !collapsed[q.questionId];
          return (
            <section key={q.questionId} className="mt-6 px-5">
              <button
                type="button"
                aria-expanded={isExpanded}
                onClick={() =>
                  setCollapsed((prev) => ({ ...prev, [q.questionId]: !prev[q.questionId] }))
                }
                className="flex w-full items-start justify-between gap-3 text-left"
              >
                <QuestionPrompt
                  prompt={q.prompt}
                  kind={q.kind}
                  askedBy={q.askedBy}
                  isAnonymous={q.isAnonymous}
                  isStanding={q.isStanding}
                />
                <span className="mt-1 flex-shrink-0 text-inkmuted" aria-hidden>
                  {isExpanded ? "−" : "+"}
                </span>
              </button>

              {isExpanded &&
                (q.kind === "text" ? (
                  <div className="mt-3">
                    {(q.answers ?? []).map((a) => (
                      <AnswerCard
                        key={a.responseId}
                        answer={a}
                        groupId={groupId}
                        cycleId={data.cycleId}
                        questionId={q.questionId}
                        timezone={timezone}
                      />
                    ))}
                    {(q.answers ?? []).length === 0 && (
                      <div className="rounded-3xl border border-dashed border-line bg-white p-6 text-center text-sm text-inkmuted">
                        Nobody answered this one. Maybe next {cadenceNoun(frequency)}.
                      </div>
                    )}
                  </div>
                ) : (
                  <div className="mt-3">
                    <PollWidget groupId={groupId} question={q} />
                  </div>
                ))}
            </section>
          );
        })}

        <div className="mt-12 px-5 text-center text-sm text-inkmuted">
          <div className="mb-1 font-display text-2xl text-ink">
            {frequency === "weekly"
              ? `That's a wrap on the ${short} edition 🎈`
              : `That's a wrap on ${short} 🎈`}
          </div>
          <p>
            The next edition opens soon.{" "}
            <Link to={`/g/${groupId}/upcoming`} className="font-semibold text-grape">
              Suggest a question
            </Link>{" "}
            anytime.
          </p>
        </div>
      </div>
    </GiphyLookupProvider>
  );
}
