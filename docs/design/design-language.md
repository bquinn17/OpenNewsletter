# Design language

What the app should look and feel like, and the patterns that get it there. Read this before building or changing any screen. The token values and page-by-page behavior live in [`frontend.md`](frontend.md): colors in §4.2, type in §4.3, renderers in §9, accessibility in §11 and motion in §19. This page says why they are the way they are, and how to use them on something new.

---

## 1. What we're going for

OpenNewsletter is made for a small group of friends who already know each other. Each edition is something they made together: a few questions, everyone's answers and photos, then comments and reactions. The app should feel like **a warm, personal magazine that arrives once a month**, not a productivity tool and not a social feed.

Every screen is aiming for four things:
- **Clean but fun.** Calm white cards on a soft lavender-to-blush canvas, with vivid color and motion saved for the moments that matter.
- **Effortless.** Answering never feels like filling in a form. Work saves itself, nothing is lost, and the next step is always obvious.
- **Made for reading.** A published edition is read top to bottom on a phone. The answers are the content, and controls stay out of their way.
- **Accessible by default.** Every text color passes contrast, everything works by keyboard, and motion respects the system setting. None of this is an add-on.

When a rule below doesn't cover a case, decide by asking which choice better serves those four.

## 2. Principles

1. **The answers are the content.** On a published edition, the friends' words and photos get the space. Controls appear only once they're in use or tapped: reactions show the emoji already used plus one add button, and the comment composer is a single "Add a comment…" line until it's opened ([`frontend.md` §7.2](frontend.md#72-newsletterpage-ggnc)). Don't add counts, badges or summary rows above the answers; they push the first answer below the fold.
2. **Loud for accomplishments, quiet for routine.** Voting, reacting and finishing the edition get a flourish. Navigating, typing and saving stay fast and still ([`frontend.md` §19](frontend.md#19-motion)). A new animation has to mark something the member did that's worth celebrating.
3. **One meaning per color.** Each accent means one thing everywhere (§3). Color always comes with text or an icon, never as the only signal.
4. **Never make the member manage their work.** Drafts autosave, non-empty answers publish themselves at close, and **Done** moves on to the next unanswered question ([`frontend.md` §7.3](frontend.md#73-respondpage-ggncrespondq)). Don't add Save buttons, "are you sure you want to leave" prompts or manual publish steps.
5. **Phone first, installed app.** Design at 390px wide first. The app runs as an installed PWA, so fixed bars respect the safe areas, images open in the in-app lightbox rather than a browser tab, and nothing depends on hover.
6. **One component per job.** Use the shared components in §6 rather than restyling a `<button>` or `<span>` inline. That keeps every screen consistent, and a fix in one place reaches all of them.

## 3. Color

The palette is in [`frontend.md` §4.2](frontend.md#42-theming). Here is how to use it.

| Accent | Means | Use it for |
|---|---|---|
| coral | the primary action, the open phase, urgency | the main button on a screen, the countdown, the open edition |
| grape | links and secondary controls, the voting phase, "your pick" | text links, the "+" attach button, your vote |
| mint | success, published | ✓ answered, the published phase |
| sun | draft, warning | unsaved changes, "pick one" |
| danger | destructive actions and errors | delete, remove, revoke, leave, and every error message |

**Recipes:**

| You need | Write |
|---|---|
| Accent-colored text, on white or on its own tint | `text-coral-ink`, `text-grape-ink`, `text-mint-ink`, `text-sky-ink` or `text-sun-ink` |
| A tinted surface behind accent text | `bg-grape/10 text-grape-ink` (the `Pill` tones already do this) |
| A vivid fill with text on it | ink text: `bg-coral text-ink`. Gradients and avatar colors also carry ink text. |
| Destructive or error text | `text-danger`, and `bg-danger/[.04]` behind an inline error alert |
| Secondary text | `text-inkmuted` |

**Rules:**
- **Never write a bare accent as text** (`text-coral`, `text-grape`, `text-mint`, `text-sky`, `text-sun`). Those shades fail WCAG AA as text; they're for fills, borders, dots and icons on dark backgrounds.
- **Coral is never destructive.** Delete and the primary action must not look alike.
- **Vivid colors keep ink text.** White text on a bright fill only passes when the fill is darkened until it looks muddy, so use ink instead.
- **Group identity is the group's gradient** (`utils/gradient.ts`). It appears on the group's own surfaces, such as the open-edition hero card. Edition phase is the pastel phase tint (`utils/phase.ts`) on the page header and the date tiles.
- **Light theme only.** There are no `dark:` styles. Because colors are CSS variables, a dark mode later ([#43](https://github.com/bquinn17/OpenNewsletter/issues/43)) means redefining the variables, so never hard-code a hex value in a component.

## 4. Type

Two families, each with one job ([`frontend.md` §4.3](frontend.md#43-typography)):
- **Fraunces (`font-display`)** is the editorial voice: page titles, question prompts, edition names and celebration headlines. It's what makes the app feel like a magazine.
- **Plus Jakarta Sans** is everything else: body text, buttons, labels and metadata.

| Role | Classes |
|---|---|
| Page title (in `PageHeader`) | `font-display text-lg font-bold` |
| Question prompt | `font-display text-xl font-bold leading-tight` (`QuestionPrompt`) |
| Celebration or empty-state headline | `font-display text-2xl font-bold` |
| Section label ("Taking suggestions", "Type") | `text-xs font-bold uppercase tracking-widest text-inkmuted` |
| Meta line above a prompt | the same label style, joined with " · " ("Poll · Sam asked") |
| Body | the default, 16px |
| Published answers | `MarkdownBody size="reading"`: 17px, line-height 1.65, a 65-character measure |
| Secondary detail | `text-sm text-inkmuted` or `text-xs text-inkmuted` |

Stack at most one label above a heading. Merge extra facts into one meta line rather than stacking uppercase labels.

## 5. Surfaces and layout

- **Canvas.** The lavender-to-blush gradient (`.app-container`). Cards sit on it in white.
- **Width.** Full width on a phone, capped inside the app card on larger screens (`frontend.md` §4.1). Fixed bars stay inside that width: `mx-auto w-full md:max-w-3xl lg:max-w-2xl`.
- **Page gutter.** `px-5` for page content. Bars and headers use `px-3` to `px-4`.
- **Rhythm.** `space-y-3` between cards in a list, and `mt-5` to `mt-6` between sections.

| Surface | Recipe |
|---|---|
| Content card | `rounded-3xl border border-line bg-white p-5 shadow-soft` |
| Row in a list (an edition, a question) | the content card as a `Link`, with a tile or icon on the left and `→` on the right |
| Hero (the one thing that needs attention now) | the group gradient, `rounded-3xl`, `shadow-pop` |
| Dialog | `rounded-3xl` to `rounded-4xl`, `bg-white p-5` to `p-6`, `shadow-pop` (`ConfirmDialog`, `CompletionCelebration`) |
| Card on a signed-out page (Join, Sign in) | `rounded-4xl bg-white p-5 shadow-card` |
| Menu or popover | `rounded-2xl border border-line bg-white p-1 shadow-pop` |
| Pill, chip, button | `rounded-full` |
| Small inputs and tiles | `rounded-2xl` |

Shadows have three steps: `shadow-soft` for resting cards, `shadow-card` for the lifted cards on the signed-out pages, and `shadow-pop` for whatever should stand out or float over content (the primary button, the hero, dialogs, menus, the bottom bar).

## 6. Components to reuse

| Need | Use | Notes |
|---|---|---|
| A button | `Button`, or `buttonClassName()` for a `Link`/`<a>` | `primary` (coral, one per screen), `ink` (strong secondary), `ghost` (outlined), `soft` (quiet), `danger` (destructive). Sizes `sm`/`md`/`lg`. Press feedback is built in. |
| A status or tag | `Pill` | Tones `ink`, `coral`, `grape`, `mint`, `sky`, `sun`, `muted`; each already pairs its tint with the `-ink` text. |
| The top of a page | `PageHeader` | `eyebrow` (context), `title`, `back`, `rightSlot` (one compact control), and `phase` inside an edition. It's sticky and clears the safe area. |
| A page that failed to load | `PageErrorState` | "Couldn't load…" plus **Try again**. |
| Confirming something destructive | `ConfirmDialog tone="danger"` | Focuses **Cancel**, so Enter doesn't delete. |
| A short confirmation | `useToasts().push` | Toasts spring up and swipe away. |
| Tabs | `TabBar`, paired with a `role="tabpanel"` | Keep the tab in the URL (`?tab=`) so links and reloads land on it. |
| A person | `Avatar` with `avatarColorClass` | Falls back to a hashed color, never a bare letter. |
| Viewing an image | `Lightbox` | Never open a new browser tab. |
| Attaching a photo or GIF | `AttachMenu` ("+") | The whole composer is the drop target. |
| Save state | `SaveStateDot` / `DraftStatusBadge` | A dot and a short label, a check once saved. |
| Loading | `.skeleton` blocks shaped like the content | For lists and cards whose shape is known. `Spinner` is for waits with no known shape (signing in, loading `/config`) and small inline waits. Never `animate-pulse`. |
| Celebration | `useCelebration().celebrate()` (`{ big: true }` for finishing the edition) | Plays `ConfettiBurst`. |
| An icon | `lucide-react`, usually `h-4 w-4` | `aria-hidden` on the icon; an icon-only button gets an `aria-label`. Never a text glyph (`×`, `＋`, `←`) as an icon. |

If a screen needs something none of these cover, add a component under `components/ui/` and list it here, rather than styling a one-off.

## 7. Page patterns

- **Header stack.** The app bar, then `PageHeader`, then any sticky strip under it (the edition's question progress bar, pinned prompts). Each layer is opaque and sticks at the measured height of the ones above it (`useElementHeight`), never a guessed `top-*` offset.
- **Bottom action bar.** For a page with one ongoing task (Respond): fixed to the bottom, inside the app width, padded by `env(safe-area-inset-bottom)`, an ink bar with the state on the left and one primary button on the right. Labels stay short enough not to wrap at 390px.
- **One primary action per screen.** It's the coral `Button`. Everything else is `ghost`, `soft` or a text link.
- **Progressive disclosure.** Show the collapsed form of a control and expand it on tap, like the comment composer and collapsed threads. A dropzone, form or picker that isn't in use doesn't take space.
- **Empty states.** A large emoji, one friendly sentence and, when there is one, the action that fills the space ("No one's suggested a question yet." with **Suggest a question**). Centered, `px-5 pt-8 text-center`.
- **Errors.** Inline errors sit next to the field in `text-danger`, announced with `aria-live="polite"`. A failed page load uses `PageErrorState`. Copy says what failed and offers a retry.
- **Progress.** Show progress as a bar or notched segments, with the count in text beside it ("2 of 5 answered").
- **Dates and times** are always in the group's timezone (`formatInZone`), never the viewer's.

## 8. Motion

The moments, tokens and rules are in [`frontend.md` §19](frontend.md#19-motion). When adding motion:
- Use the duration tokens (`duration-fast`, `duration-base`, `duration-slow`) and easings (`ease-spring` for playful, `ease-smooth` for everything else). Don't invent new timings.
- Write CSS motion as `motion-safe:` utilities. Effects started from script go through `utils/motion.ts` (`prefersReducedMotion`, `withViewTransition`).
- Add a row to the §19 table for any new moment.
- Celebrate what the member did, not what the app did: a vote, a reaction, a finished edition. Not a page load or a routine save.

## 9. Voice and copy

The app talks like a friend in the group, not like software.
- **Warm, short and plain.** "You're all caught up", not "No pending items". Second person ("you"), contractions welcome.
- **Use the glossary's words** ([`overview.md` §5](../overview.md#5-glossary-use-these-terms-exactly)): edition, question, answer, comment, reaction, member, group. The UI says "edition" where the code says "cycle".
- **Buttons are verbs in sentence case**: **Done**, **Suggest a question**, **Try again**.
- **Errors say what failed and what to do**: "Couldn't post your comment — try again."
- **Emoji are seasoning.** One for a celebration or an empty state ("That's a wrap on November 🎈"), none in labels or buttons.
- **Celebrations are brief**: a short Fraunces headline, at most one line of follow-up, and a single dismiss button ("You completed the newsletter!" then **Nice!**).

## 10. Checklist for a new or changed screen

Before opening the PR, check these by hand; CI doesn't enforce them yet ([#123](https://github.com/bquinn17/OpenNewsletter/issues/123)):
- [ ] Every text color passes contrast: `-ink` shades for accent text, `text-danger` for errors, ink on vivid fills, no bare `text-coral`/`text-grape`/`text-mint`/`text-sky`/`text-sun`.
- [ ] Each accent keeps its meaning (§3), and nothing signals by color alone.
- [ ] One primary (coral) action.
- [ ] Built from the shared components in §6, including `lucide-react` icons rather than text glyphs.
- [ ] No `focus:outline-none`. The global `:focus-visible` outline stays.
- [ ] Motion is `motion-safe:` or checks `prefersReducedMotion`, and celebrates only accomplishments.
- [ ] Loading uses `.skeleton` where the content's shape is known, errors use `text-danger` or `PageErrorState`, and empty states have an emoji, a sentence and an action.
- [ ] Checked at 390px: nothing wraps awkwardly, and fixed bars clear the safe areas.
- [ ] Copy follows §9 and the glossary.
- [ ] The owning section of [`frontend.md`](frontend.md) is updated, and so is this page if you added a pattern or component.
