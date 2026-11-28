import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { useGroup } from "../../api/queries";
import type { components } from "../../types/api";
import { avatarColorClass } from "../../utils/avatarColor";
import { Avatar } from "../ui/Avatar";

type Voter = components["schemas"]["PollVoter"];

// Avatars shown before the rest collapse into a "+N" chip.
const MAX_AVATARS = 5;

// A voter who has left the group: a greyed-out bubble with their initial.
const DEPARTED_AVATAR_CLASS = "bg-inkmuted/25 text-inkmuted";

type Props = {
  groupId: string;
  optionLabel: string;
  voters: Voter[];
};

/**
 * Who picked one option of a published, non-anonymous poll (`docs/design/engagement.md` §3.5).
 * Colour and photo come from the group's members, like `AnswerCard`'s author. A voter who has
 * left the group isn't in that list, so their bubble is greyed out, with their initial and the
 * name the server sent. Tapping the row opens the full list of names.
 */
export function PollVoters({ groupId, optionLabel, voters }: Props) {
  const { data: group } = useGroup(groupId);
  const [open, setOpen] = useState(false);
  if (voters.length === 0) return null;

  const shown = voters.slice(0, MAX_AVATARS);
  const extra = voters.length - shown.length;
  const names = voters.map((v) => v.displayName).join(", ");
  // Until the member list loads, nobody counts as departed, so no bubble flashes grey.
  const departed = new Set(
    group
      ? voters.filter((v) => !group.members.some((m) => m.userId === v.userId)).map((v) => v.userId)
      : [],
  );

  return (
    <>
      <button
        type="button"
        onClick={() => setOpen(true)}
        aria-label={`${voters.length} vote${voters.length === 1 ? "" : "s"}: ${names}`}
        className="mt-2 flex items-center rounded-full focus:outline-none focus-visible:ring-2 focus-visible:ring-coral/30"
      >
        <span className="flex -space-x-2">
          {shown.map((voter) => {
            const member = group?.members.find((m) => m.userId === voter.userId);
            return (
              <Avatar
                key={voter.userId}
                name={voter.displayName}
                colorClassName={
                  member
                    ? avatarColorClass(member.avatarColor)
                    : departed.has(voter.userId)
                      ? DEPARTED_AVATAR_CLASS
                      : undefined
                }
                url={member?.avatarUrl}
                size="xs"
                ringed
              />
            );
          })}
        </span>
        {extra > 0 && (
          <span className="ml-1.5 rounded-full bg-cream px-2 py-0.5 text-xs font-semibold text-inkmuted">
            +{extra}
          </span>
        )}
      </button>
      {open && (
        <VotersDialog
          label={optionLabel}
          voters={voters}
          departed={departed}
          onClose={() => setOpen(false)}
        />
      )}
    </>
  );
}

function VotersDialog({
  label,
  voters,
  departed,
  onClose,
}: {
  label: string;
  voters: Voter[];
  departed: Set<string>;
  onClose: () => void;
}) {
  const closeRef = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    closeRef.current?.focus();
    const prevOverflow = document.body.style.overflow;
    document.body.style.overflow = "hidden";
    function onKey(e: KeyboardEvent) {
      if (e.key === "Escape") onClose();
    }
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("keydown", onKey);
      document.body.style.overflow = prevOverflow;
    };
  }, [onClose]);

  return createPortal(
    <div
      role="dialog"
      aria-modal="true"
      aria-label={`Votes for ${label}`}
      className="fixed inset-0 z-50 flex items-center justify-center p-5"
    >
      <button
        type="button"
        aria-label="Dismiss"
        onClick={onClose}
        className="absolute inset-0 bg-ink/40 backdrop-blur-sm"
        tabIndex={-1}
      />
      <div className="relative w-full max-w-sm animate-pop rounded-3xl border border-line bg-white p-5 shadow-pop">
        <h2 className="font-display text-xl font-bold leading-tight">{label}</h2>
        <ul className="mt-3 max-h-[50vh] space-y-1 overflow-y-auto text-sm">
          {voters.map((voter) => (
            <li key={voter.userId}>
              {voter.displayName}
              {departed.has(voter.userId) && (
                <span className="ml-2 text-xs text-inkmuted">Left the group</span>
              )}
            </li>
          ))}
        </ul>
        <div className="mt-5 flex justify-end">
          <button
            type="button"
            ref={closeRef}
            onClick={onClose}
            className="rounded-full bg-ink px-4 py-2 text-sm font-bold text-white hover:opacity-90"
          >
            Close
          </button>
        </div>
      </div>
    </div>,
    document.body,
  );
}
