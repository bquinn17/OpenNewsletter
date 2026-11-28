# Decisions

The owner's standing decisions that shape the design: what was decided, why, and which page documents the resulting behaviour. Code comments and the design docs cite the numbered ones by ID ("D8"), so the IDs are stable and never reused.

Each decision is already written into its design page as current behaviour. This page records the reasoning. For how and when each one landed (bugs found, test deltas), see [`plans/archive/progress-log.md`](../plans/archive/progress-log.md). Questions still waiting on the owner are listed under "Open owner questions" in [`plans/PROGRESS.md`](../plans/PROGRESS.md).

---

## Plan review (D1–D12)

A full read-through of the design after the hardening milestone turned up twelve questions for the owner. All twelve are decided and implemented.

<a id="d1"></a>
### D1 — Sessions persist in `localStorage`

**Decision.** The SPA keeps its Cognito tokens in `localStorage`, not `sessionStorage`, and logout revokes the refresh token.

**Why.** An installed PWA should stay signed in between launches. XSS could read tokens from either storage, so the exposure doesn't change; what changes is lifetime, since a stolen refresh token stays valid for up to 30 days unless revoked. The CSP is the main mitigation, and revoking at logout closes the window for a token stolen earlier.

**Where.** [`frontend.md` §6](design/frontend.md#6-auth-in-the-spa), [`auth.md` §8](design/auth.md#8-logout), threat model in [`auth.md` §12](design/auth.md#12-threat-model-considerations).

<a id="d2"></a>
### D2 — Non-empty drafts auto-publish at close

**Decision.** When a cycle closes, the tick publishes every non-empty draft before it flips the cycle to `published`. Non-empty means a text answer with a body or images, or a poll pick. Empty drafts stay drafts. A poll pick saves as a draft as soon as it's made. While an answer is still an unpublished draft, the response editor says it will be published at close. Deadline reminders count a non-empty draft as answered.

**Why.** A member who wrote an answer shouldn't be left out of the edition for not pressing a button. Running the sweep before the condition-guarded status flip also makes the close crash-safe, because a tick that dies midway leaves the cycle `open` and the next tick finishes the job.

**Where.** [`lifecycle.md` §5.3](design/lifecycle.md#53-publishnl), [`notifications.md` §7.2](design/notifications.md#72-per-recipient-body-customization), [`frontend.md` §7.3](design/frontend.md#73-respondpage-ggncrespondq).

<a id="d3"></a>
### D3 — Seven-day response window by default

**Decision.** `responseWindowDays` defaults to 7 (`DEFAULT_RESPONSE_WINDOW_DAYS` in `backend/crates/shared/src/config.rs`), and all three reminder offsets (96, 48 and 24 hours before close) fire. Groups may still choose 1–28 days, or 1–7 on a weekly deployment ([cycle cadence](#cycle-cadence)).

**Why.** The earlier default was 4 days, which left no room for the 96-hour reminder. With 7 days, all three reminders fire. Groups created before the change keep their stored value until an admin edits it.

**Where.** [`lifecycle.md` §4.2](design/lifecycle.md#42-default-schedule-per-group), [`notifications.md` §7.1](design/notifications.md#71-algorithm).

<a id="d4"></a>
### D4 — Promotion order: most votes, then oldest

**Decision.** At promotion, candidates are ranked by vote count (highest first), then by suggestion time (oldest first), then by question id. Candidates with no votes still fill any remaining slots. Promotion reads the whole candidate pool and sorts it in memory, and `GET …/candidate-questions?sort=top` uses the same comparator (`CandidateQuestion::promotion_order`).

**Why.** What the UI shows as "top" must match what actually gets promoted. Breaking ties by age rewards the members who suggested first. The `#VOTES` GSI orders ties differently, so promotion doesn't use it.

**Where.** [`lifecycle.md` §5.2](design/lifecycle.md#52-promote_and_opennl), [`api.md` §6.1](design/api.md#61-get-groupsgroupidcandidate-questions).

<a id="d5"></a>
### D5 — Production's first admin is an email-bound invite

**Decision.** `scripts/bootstrap_admin.py --env prod` reads `BOOTSTRAP_ADMIN_EMAIL`. In one conditional transaction it creates the first group and an admin invite that only that email, verified through Google, can redeem. The `admin-bootstrap` password client exists in dev only.

**Why.** Production has no password sign-in at all, so there's no password surface to attack, and the first admin signs in the same way every other member does.

**Where.** [`auth.md` §9](design/auth.md#9-bootstrap-admin--first-group), the bound-email check in [`auth.md` §4.2](design/auth.md#42-algorithm), and "Bootstrap the production admin" in [`operations/runbook.md`](operations/runbook.md).

<a id="d6"></a>
### D6 — Dev deploys on every merge; prod deploys when the owner pushes `release`

**Decision.** `deploy.yml` deploys every push to `main` to dev. `release.yml` deploys every push to the `release` branch to prod, and that push is the manual gate (`git push origin main:release`). Only the owner can update `release`, it can't be force-pushed or deleted, and only it can deploy through the `production` environment. Prod refuses a commit that isn't on `main` or hasn't deployed to dev, and deploys dev's Lambda build for that commit unchanged. Each deploy ships the backend, then the frontend, from one commit. API changes are expand → contract. The service worker activates new builds promptly (`skipWaiting` plus `clients.claim`).

**Why.** One build ships unchanged, so what reached prod is exactly what ran in dev. A branch push, rather than an approval on every `main` run, means no prod run sits waiting after each merge, the tip of `release` always shows what's in prod, and releasing is one deliberate command. An installed PWA keeps running its old code until its service worker updates, so the backend must keep serving the previous frontend release for a while. Prompt activation keeps that window short without reloading the page mid-session, which `autoUpdate` would do.

**Where.** [`testing-and-ci.md` §6.4](development/testing-and-ci.md#64-deployyml-and-releaseyml--dev-auto-deploy-prod-on-release), the pre-flight checklist in [`coding-standards.md` §8](development/coding-standards.md#8-pre-flight-checklist-for-any-code-writing-task), and [`.github/workflows/README.md`](../.github/workflows/README.md#the-release-branch-and-the-production-environment).

<a id="d7"></a>
### D7 — Run for about $1–2 a month

**Decision.** Use one Secrets Manager secret per environment (`opennewsletter/{env}`). Create alarms in prod only and stay within the 10 free alarm metrics. Keep each environment's dashboard within the 50 metrics a free dashboard may reference. Keep one account-wide $5 budget in `CiStack`. Put DynamoDB on the AWS-owned key.

**Why.** As first built, the stacks would have cost about $7–8 a month, nearly all of it fixed charges that didn't depend on usage: three secrets per environment ($2.40) and about 30 alarm metrics per environment (about $5). The dashboard was another: at 67 metrics it billed $3 a month per environment, most of dev's bill.

**Where.** [`infrastructure.md` §12](design/infrastructure.md#12-cost-expectations), the combined secret in [`operator-setup.md` §7](operations/operator-setup.md#7-combine-credentials-into-one-secrets-manager-secret-per-env).

<a id="d8"></a>
### D8 — Media deletes are real

**Decision.** Deleting an image or avatar removes the S3 objects and deletes the row. Buckets aren't versioned. The UI warns that the delete is permanent. A deleted object's presigned URLs 403 immediately ([presigned S3 media](#presigned-s3-media)).

**Why.** A member who deletes a photo expects it gone, not hidden.

**Where.** [`media.md` §8.0](design/media.md#80-explicit-deletion), [`api.md` §9.4](design/api.md#94-delete-uploadsimageid).

<a id="d9"></a>
### D9 — Shared-device privacy is accepted as-is

**Decision.** On a shared device, some local state can outlive logout: the draft mirror and the service worker's cached images. This is accepted.

**Why.** The risk predates D1, and D1 doesn't make it materially worse. The service worker never caches API responses, so another user can't be served one person's data offline.

**Where.** [`auth.md` §12](design/auth.md#12-threat-model-considerations), [`frontend.md` §5.2](design/frontend.md#52-service-worker--caching-strategy).

<a id="d10"></a>
### D10 — Cycle-settings changes apply from the next new cycle

**Decision.** When an admin changes `questionsPerCycle`, `votesPerUserPerCycle`, `responseWindowDays` or `timezone`, no existing cycle changes. The `open` cycle and the already-scheduled `voting` cycle keep their dates, question count and vote cap, and the first cycle created after the change (the successor the tick creates when the current `voting` cycle opens) uses the new settings. Each cycle copies the question and vote counts onto its own row when it's created. The settings form says cycle setting changes "apply from the next new cycle".

**Why.** Moving a live cycle's open or close interacted badly with the weekly cadence: a rescheduled `voting` cycle could open before the `open` one closed, leaving two cycles open at once. Rescheduling also needed an error path for closes that would land in the past. Leaving scheduled cycles alone means members never see a date they were told change underneath them, and the scheduling rules live in one place, the tick. Fixing the vote cap per cycle means a lowered cap never strands votes already cast above it, and a cycle's question count is known while members are still voting.

**Where.** [`lifecycle.md` §6](design/lifecycle.md#6-settings-changes-mid-cycle), [`api.md` §4.3](design/api.md#43-patch-groupsgroupid).

<a id="d11"></a>
### D11 — Flat comments, Web Push and the admin UI as built

**Decision.** Comments stay flat. Web Push and the admin UI stay as built. Threaded comments and comments or reactions on poll questions are not built.

**Why.** A small group's threads are short, and flat lists are simpler to read on a phone. The designs for the deferred features are kept in [`future-ideas.md`](../plans/future-ideas.md) so they can be picked up later.

**Where.** [`engagement.md` §1](design/engagement.md#1-comments), [`future-ideas.md` §1](../plans/future-ideas.md#1-reply-comments)–§2.

<a id="d12"></a>
### D12 — No per-PR CI stacks

**Decision.** End-to-end tests run against the long-lived `dev` stack. Ephemeral per-PR `ci-pr-*` stacks are not built.

**Why.** Per-PR isolation isn't worth the extra stacks, deploy time and clean-up machinery for a project this size. The design is kept in [`future-ideas.md` §3](../plans/future-ideas.md#3-ephemeral-per-pr-ci-stacks).

**Where.** [`environments.md` §11](development/environments.md#11-ephemeral-ci-stacks).

---

## Other standing decisions

<a id="apple-idp-dropped"></a>
### Sign in with Apple is not offered

Sign in with Apple requires a paid Apple Developer membership ($99/yr), so the user pool federates Google and Facebook only. Adding Apple back means restoring the IdP construct in `AuthStack`, its config fields and the operator-setup step. See [`infrastructure.md` §4.2](design/infrastructure.md#42-identity-providers-federated).

<a id="broken-drafts"></a>
### Broken drafts are retried, then skipped

One draft that can't be published must not hold the whole edition back. The close sweep carries on past a failing draft and keeps the cycle `open`. After `AUTO_PUBLISH_MAX_FAILED_SWEEPS` failing ticks, it publishes without that draft and emits the `AutoPublishAbandoned` metric, which the cycle-tick alarm counts. See [`lifecycle.md` §5.3](design/lifecycle.md#53-publishnl) and the operator procedure in [`operations/runbook.md`](operations/runbook.md).

<a id="field-errors"></a>
### Field errors name the field, and the reason is a code

A 422's `fieldErrors[]` entries carry one plain field name each, and the reason goes in `code`, a `FieldErrorCode` enum in `shared/openapi.yaml`. Clients switch on the code; they never parse a compound field name. See [`api.md` §1.1](design/api.md#11-error-format).

<a id="ci-hardening"></a>
### CI can't read user data, and every action is SHA-pinned

The pull-request `cdk diff` job runs the branch's own code, so its role assumes no CDK bootstrap role and can only read stack templates. Every `uses:` in the workflows is pinned to a full commit SHA, and Dependabot bumps them in one weekly PR. See [`testing-and-ci.md` §6](development/testing-and-ci.md#6-github-actions-workflows) and [`.github/workflows/README.md`](../.github/workflows/README.md).

<a id="membership-cache"></a>
### Up to 60 seconds of stale member access after removal is accepted

Each Lambda container caches a caller's memberships for `MEMBERSHIP_CACHE_TTL_SECONDS` (60 s). A removed member can keep reading the group for up to that long. Admin powers aren't cached: every admin check reads the membership row, so a demoted or removed admin loses them at once and can't, for example, mint an invite to get back in. See [`auth.md` §11](design/auth.md#11-tenant-authorization-helper).

<a id="home-shows-one-group"></a>
### Home shows one group, and there is no bottom tab bar

Home lists only the group picked in the header's group switcher, rather than a section per membership under a switcher that didn't affect it. The mobile `BottomNav` is gone: its tabs duplicated Home's edition rows and the header (logo, avatar menu → Settings), and it covered RespondPage's own bottom bar. See [`frontend.md` §4.1](design/frontend.md#41-shell) and [§7.1](design/frontend.md#71-homepage-).

<a id="presigned-s3-media"></a>
### Images are served from private S3 by presigned URL

API responses carry short-lived S3 presigned GET URLs for every image and avatar, signed by the handler's own Lambda role after its usual membership check. No signing key is stored anywhere. The processed variants of images and avatars share one bucket. Images load in CORS mode (`crossorigin="anonymous"`) so the service worker sees real response statuses, and it caches by object path, so a fresh signature doesn't mean a fresh download and published editions work offline.

**Why.** It keeps membership-based isolation (a public bucket wouldn't) without a long-lived credential (an IAM-user signing key would add one), and it's the presigning mechanism uploads already use. URLs arrive inline with the data, so an image needs no separate auth request before it loads. A CDN isn't an option: this AWS account can't create CloudFront resources, and S3's free egress covers this scale. See [`media.md` §4](design/media.md#4-serving-presigned-s3-gets) and [§6.1](design/media.md#61-why-presigned-s3-decision-record), [`infrastructure.md` §5](design/infrastructure.md#5-mediapersistentstack-and-mediapipelinestack).

<a id="originals-deleted-on-success"></a>
### Originals are deleted once processed

`lambda-image-process` deletes each uploaded original as soon as the row is `ready`, or terminally `failed`. A 7-day lifecycle rule on `uploads/` catches anything left behind. This answers the open question of whether to keep originals.

**Why.** Originals were the only media storage that grew without bound, and they kept uploaded EXIF/GPS metadata that the re-encoded variants don't carry. The cost is that variants can't be regenerated at new sizes from full-size uploads. See [`media.md` §5.1](design/media.md#51-trigger-configuration) and [§8.1](design/media.md#81-orphan-originals).

<a id="avatars-cached-90-days"></a>
### Avatars are cached for 90 days

A device keeps an avatar for 90 days: the service worker's `media-avatars` cache expires entries then, and the processed object's `Cache-Control` matches. Images stay at 30 days in the service worker. Changing an avatar (photo or colour) refetches every query that shows member avatars.

**Why.** Avatars appear on almost every screen and change rarely, and an avatar's bytes never change under its key: a new avatar gets a new `avatarId`, so a new path that misses every cache. The cost is that a replaced or deleted avatar can stay in a device's cache for up to 90 days, though nothing references its path any more ([D8](#d8)'s accepted residual copies). See [`media.md` §11.3](design/media.md#113-serving).

<a id="demo-mode"></a>
### A demo at `/demo`, on mock data, that writes nothing

The deployed site serves a demo at `/demo`: the normal app on the in-memory mock, linked from the signed-out home screen ("See a demo") and shareable as any `/demo/...` URL. Whether a page is the demo depends only on the URL it loaded at. Leaving `/demo` in any way leaves the demo, and so does a sign-in, here or in another tab. The demo makes no writes to the API, S3 or the push service, and keeps its client state in memory rather than browser storage. Signed-in visitors can use it, and a banner on every page says it's a demo.

**Why.** It lets people see the app before they have an invite, with no second GitHub Pages build and no backend cost: the demo never reaches API Gateway. A URL prefix rather than a stored flag means there is no "in the demo" state that could outlive the demo. Keeping its state in memory, rather than clearing storage on exit, means no exit path can leave anything behind, and a visitor's real session and drafts are never touched. See [`frontend.md` §17](design/frontend.md#17-demo-mode).

<a id="hosted-dev-frontend"></a>
### Every push to `main` deploys dev, frontend included; prod's site lives in its own repo

`deploy.yml` deploys dev, backend and frontend, on every push to `main` (`DEPLOY_ENABLED=true`). The dev frontend is built from the outputs of the stacks it just deployed and served from this repo's GitHub Pages site at `dev.betterloop.site`. Prod deploys when the owner pushes `release` ([D6](#d6)). Its frontend publishes to the `gh-pages` branch of a separate repo (`PROD_PAGES_REPO`, [`bquinn17/betterloop-site`](https://github.com/bquinn17/betterloop-site)), pushed with a deploy key.

**Why.** A merged change should be live on dev without anyone running `make deploy-dev`, and a hosted dev site is what the owner and testers actually use. A repo hosts only one Pages site, so dev and prod can't both be served from this one. Moving prod to its own repo keeps the live dev site where it is, and keeps prod on free GitHub Pages, consistent with the idle-backend principle. See [`testing-and-ci.md` §6.4](development/testing-and-ci.md#64-deployyml-and-releaseyml--dev-auto-deploy-prod-on-release) and [`operator-setup.md` §10](operations/operator-setup.md#10-prod-frontend-pages-repo).

<a id="cycle-cadence"></a>
### Cycle cadence is set per deployment: dev weekly, prod monthly

**Decision.** The `CYCLE_FREQUENCY` Lambda environment variable (`monthly` or `weekly`) chooses the cadence for a whole deployment. `CYCLE_WEEKLY_START` (default `sun 21:00`, group-local) sets when weekly cycles open. With the default 7-day window, that's also when the previous edition publishes. Weekly cycle ids are `yyyymmdd`. A weekly response window is capped at 7 days. A monthly deployment keeps month-name labels. A weekly one labels each edition by its publication date, the scheduled close until it publishes.

**Why.** Dev needs to exercise a full cycle in days, not a month, and a weekly schedule is the requested behaviour there. A per-deployment setting keeps the monthly code path and prod data unchanged, where a per-group setting would add a group field and UI. Anchoring weekly cycles on their open time, rather than on publication, keeps one schedule model for both cadences. Month names can't tell weekly editions apart, and the publication date is the date members know an edition by.

**Where.** [`lifecycle.md` §13](design/lifecycle.md#13-cycle-cadence), [`api.md` §2.1](design/api.md#21-get-config), [`frontend.md` §14a](design/frontend.md#14a-client-derived-display-data-not-api-fields), [`infrastructure.md` §2](design/infrastructure.md#2-configpy).

<a id="first-cycle-by-tick"></a>
### The cycle tick creates a group's first cycle

**Decision.** `scripts/bootstrap_admin.py` and `scripts/seed_dev_data.py` write a new group with a marker on its `META` row (`gsi2pk = GROUP_STATUS#awaiting_first_cycle`) and no Newsletter row. The next cycle tick creates the group's first `voting` cycle at the deployment's cadence and removes the marker in the same transaction. The seed script writes no deadlines: to fast-forward a cycle, call `POST /admin/dev/tick/cycle` with `advanceCycleClosesBy`.

**Why.** The scripts held a Python copy of the scheduling rules, which had already drifted from the Rust copy (window caps), and they had to guess the deployed cadence from stack outputs. With one implementation, a script can't create a first cycle that the Lambdas would schedule differently. The cost is a wait of up to 5 minutes for the first cycle, or one dev tick call.

**Where.** [`lifecycle.md` §4.2](design/lifecycle.md#42-default-schedule-per-group), [`data-model.md` §2](design/data-model.md#2-entity-catalog), [`environments.md`](development/environments.md).

<a id="own-signin-page"></a>
### The app has its own sign-in and sign-up pages; Cognito's hosted page is never shown

**Decision.** Sign-in starts on the app's `/signin` page, and signing up on `/join`, both in the app's theme. Each IdP button calls Cognito's `/oauth2/authorize` with `identity_provider`, so Cognito forwards straight to Google or Facebook and its hosted page never appears. Home, signed out, offers **Sign up** (an invite code, then an IdP) and **Sign in** side by side. An invite link shows a "You're invited" page rather than redirecting.

**Why.** Cognito's classic hosted page is a plain grey box that doesn't match the app, and there was no visible way to sign up. It also cost a redirect hop. Since self-signup is disabled and every account is federated, the hosted page only ever offered the two IdP buttons, which the app can draw itself. Cognito's newer branded "managed login" was the alternative. It still means a page on Cognito's domain, and it needs CDK and domain changes, with no gain over drawing two buttons.

**Where.** [`frontend.md` §6](design/frontend.md#6-auth-in-the-spa), [§7.1](design/frontend.md#71-homepage-), [§7.8](design/frontend.md#78-joinpage-joincode), [§7.10](design/frontend.md#710-signinpage-signinreturnto), [`auth.md` §2](design/auth.md#2-end-to-end-first-signup-flow).

<a id="d13"></a>
### D13 — GIFs from GIPHY are on for every group

**Decision.** Members of every group can add GIFs from GIPHY to answers and comments. There's no per-group or per-device switch. The rating is fixed at `pg-13`: search asks for it, and the renderer hides anything rated higher. The client makes every GIPHY call itself, on a free beta key that ships in the bundle (`VITE_GIPHY_API_KEY`). It sends no referrer and no cookies, and it never fires GIPHY's analytics pings or fetches a `random_id`. A build without a key hides the GIF picker and shows existing GIFs as their titles.

**Why.** GIFs are for a few friends having fun, and a setting most admins would never touch isn't worth its form control and `/config` plumbing. The owner accepted the trade-off: every reader of a page with a GIF contacts GIPHY, which sees their IP address. The mitigations keep GIPHY from linking a poster's device to its readers' devices except by timing. GIPHY's terms forbid proxying or caching its media, so it can't be re-hosted the way images are. A per-device "tap to load" switch can still be added later, on the frontend only.

**Where.** [`frontend.md`](design/frontend.md) (the attach menu, GIF picker and renderer, CSP §12.1).

<a id="audio-via-ffmpeg"></a>
### Voice clips are transcoded by a static ffmpeg in a Lambda layer

Every voice clip is transcoded to mono Opus at 24 kbps in WebM by `lambda-audio-process`, which runs a static arm64 `ffmpeg` from a Lambda layer. The same ffmpeg's decode pass gives the duration and the waveform peaks, so no `ffprobe` is shipped. The binary is John Van Sickle's static build, pinned by version and SHA-256 in `scripts/fetch_ffmpeg.sh`. His versioned old releases stay downloadable; BtbN's builds are kept for only 14 days, so a pin there would break. That build is GPL, which doesn't matter here: the binary only runs inside our Lambda and is never distributed.

**Why transcode.** Browsers record in different formats (WebM/Opus in Chrome and Firefox, MP4/AAC in Safari), and picked files can be anything, including large WAVs. Serving one format gives one playback and caching story. Opus is the most compact codec browsers play, and Safari plays it in WebM but not in Ogg. Pure Rust (`symphonia` plus libopus bindings) would leave WebM muxing, resampling and the long tail of input formats to us. MediaConvert charges per output minute and is far more than this needs. See [`media.md`](design/media.md).

<a id="early-bird-uses-last-edit-not-first-publish"></a>
### The year-in-review "Early bird" card uses the last edit, not the first publish

**Decision.** The "Early bird" card ranks members by slack — `response_close_at` minus the last time they touched any answer in the cycle (`Response.updated_at`), not by how quickly they first published. No schema change: `updated_at` already exists and is already bumped on every save, draft or published.

**Why.** Measuring from the first manual publish rewards gaming it: start a draft the moment the edition opens, publish something thin immediately, then quietly flesh it out right up to the deadline — first-publish time says "early" while the member actually used the whole window. The last edit says what actually happened. It also means auto-published drafts no longer need special-casing out of the card: their `updated_at` already reflects whenever the member last touched them, unlike `published_at`, which for an auto-published draft is always the close time itself.

**Where.** [`future-ideas.md` §11.1](../plans/future-ideas.md#111-the-cards) (the card, not yet built). The leaderboard's own timing is settled [below](#editions-answered-counted-at-close).

<a id="editions-answered-counted-at-close"></a>
### `editions_answered` is counted at close, not at first publish

**Decision.** `MemberStats.editions_answered` ([`data-model.md` §2.17](design/data-model.md#217-memberstats)) never changes while the response window is open. It's decided once, at close, by `publish(nl)`'s content check ([`data-model.md` §4](design/data-model.md#4-transactional-invariants) #4a), applied to every response row in the cycle, not just ones still `draft`: a member counts if any of their answers is non-empty at the moment of close, whatever its `status`.

**Why.** `PUT …/my-response` accepts an empty `body` even on an already-published response (`validation::body("")` is accepted, and publishing is sticky: `status` never reverts). So a count taken at first publish would credit a member who published early and then cleared their answer before close. Deciding it from the content that's actually there at close removes that gap. It also means the leaderboard no longer updates live during the response window — standing is visible only once the edition is out, which the owner preferred anyway. Poll answers are unaffected: a `pollOptionId`, once set, can't be cleared.

**Where.** [`data-model.md` §4](design/data-model.md#4-transactional-invariants) #4/#4a, [`lifecycle.md` §5.3](design/lifecycle.md#53-publishnl), `scripts/backfill_member_stats.py`.

<a id="answers-publish-at-close"></a>
### The app doesn't publish answers by hand; every non-empty answer publishes at close

**Decision.** RespondPage has no **Publish** button. Its **Done** button saves and moves on to the next unanswered question, and every save sends `publish: false`, so every non-empty answer is published by the close-time sweep ([D2](#d2)). The API still accepts `publish: true`, because installed PWAs running an older release send it. An answer published that way keeps its read-only view with an **Edit** toggle.

**Why.** Autosave already stores every answer, so a per-question **Publish** button read as "nothing is saved until I press this", the opposite of what's true. And once `editions_answered` is counted at close ([above](#editions-answered-counted-at-close)), a manual publish changes nothing a member or the group can see before the edition is out: answers are shown only when the edition publishes. Two publish paths would be kept for no benefit.

**Where.** [`frontend.md` §7.3](design/frontend.md#73-respondpage-ggncrespondq), [`api.md` §7.3](design/api.md#73-put-groupsgroupidnewsletterscycleidquestionsquestionidmy-response).

<a id="jiff"></a>
### Time math uses jiff, and every timestamp is RFC 3339 UTC at millisecond precision

**Decision.** The backend uses `jiff` instead of `chrono` and `chrono-tz`, with the IANA time-zone database compiled in (`tzdb-bundle-always`). One type, `domain::Timestamp`, writes every instant as RFC 3339 in UTC with a `Z` suffix: `YYYY-MM-DDTHH:MM:SS.sssZ` in data attributes and API fields, and `YYYY-MM-DDTHH:MM:SSZ` in key attributes. The operator scripts write the same forms.

**Why.** RustSec marks `chrono`, `chrono-tz` and `chrono-tz-build` unmaintained, with no fixed release, and advisories are fixed at the source rather than ignored. One fixed-width format matters because conditions such as `response_close_at > :now` compare stored strings, and string order matches time order only when the widths match. The millisecond form is the one JavaScript's `Date.prototype.toISOString()` writes, so the API and the frontend use the same format. Keys keep whole seconds because some are rebuilt from stored attributes, and every existing key was written that way. The time-zone database is compiled in because the Lambda runtime image isn't guaranteed to ship `/usr/share/zoneinfo`.

**Where.** [`data-model.md` §1](design/data-model.md#1-table-shape-recap), [`lifecycle.md` §5.5](design/lifecycle.md#55-time-math-rust), [`api.md` §1](design/api.md#1-general-conventions).

<a id="standing-question"></a>
### Every edition ends with a standing free-response question

**Decision.** Promotion adds one free-response question to every edition, after the voted-in ones. Its wording is in [`shared/standing-question.txt`](../shared/standing-question.txt). It doesn't use up a `questionsPerCycle` slot, nobody is credited with asking it, and groups can't turn it off.

**Why.** It gives members somewhere to share news that no suggested question asked about. It also means an edition always has something to answer, even in a cycle where nobody suggested a question.

**Where.** [`lifecycle.md` §14](design/lifecycle.md#14-the-standing-question), [`data-model.md` §2.8](design/data-model.md#28-locked-question), [`api.md` §5.2](design/api.md#52-get-groupsgroupidnewsletterscycleid).

<a id="anonymous-means-anonymous"></a>
### An anonymous question shows no name to anyone, admins and the submitter included

**Decision.** When `isAnonymous=true`, every read returns `askedBy: null`, for every caller, on candidate and locked questions alike. Admins don't see who asked, and the submitter doesn't get their own name back either, not even in the `201` from creating the question. The server still records `submitted_by`.

**Why.** Showing admins the asker meant "anonymous" wasn't anonymous to the people running the group. Showing submitters their own name on their anonymous questions made those questions look attributed, and a member reported it as a privacy bug. When everyone sees the same thing, nobody can mistake what the group sees.

**Where.** [`api.md` §6.1](design/api.md#61-get-groupsgroupidcandidate-questions), [`data-model.md` §2.8](design/data-model.md#28-locked-question).

<a id="poll-voters-shown"></a>
### A published poll shows who voted, unless its suggester made it anonymous

**Decision.** By default, the published edition shows who picked each poll option. The suggester can make a poll anonymous when suggesting it, and then only the totals are shown. The choice is fixed at creation, and polls created before it existed stay anonymous. Voters are never shown while the poll is open. A member who has left the group is still shown, because their vote still counts.

**Why.** In a small group, who picked what is half the fun of a poll. Fixing the flag at creation, and keeping old polls anonymous, means nobody's vote is shown under a rule they didn't vote under. Hiding voters until publish stops people voting along with the crowd.

**Where.** [`engagement.md` §3.5](design/engagement.md#35-anonymity), [`api.md` §5.2](design/api.md#52-get-groupsgroupidnewsletterscycleid).

---

## Design review: performance and cost

A performance, cost and security review before the first production deploy ([archived](../plans/archive/design-review-performance-cost.md)). These decisions came out of it:

- **Whole-set queries paginate.** Every Query that needs the whole set goes through `persistence::query::query_all` and follows `LastEvaluatedKey`. Only cursor-paged routes and deliberately capped reads stop early. See [`data-model.md` §3](design/data-model.md#3-access-patterns--index-map).
- **Current-cycle lookups read three rows.** `find_voting_cycle` and `find_open_cycle` read only a group's three newest `NL#` rows. This relies on cycle ids sorting chronologically (`yyyymm`, or `yyyymmdd` when weekly) and on a group gaining one successor cycle at a time. See [`data-model.md` §3](design/data-model.md#3-access-patterns--index-map).
- **The published edition reads in four concurrent waves**, not one round of reads per answer, so its latency doesn't grow with group size. See [`api.md` §5.2](design/api.md#52-get-groupsgroupidnewsletterscycleid).
- **Group defaults come from code.** `GET /config` serves group defaults from `shared::config::default_group_settings`. The hand-copied `CONFIG_JSON` environment variable is gone, after it drifted once. See [`infrastructure.md` §6.4](design/infrastructure.md#64-group-default-config-json).
- **Processed-image buckets skip Intelligent-Tiering.** Their objects are below the 128 KB minimum, so transitions would cost money and save nothing. Originals don't live long enough to tier either ([originals are deleted once processed](#originals-deleted-on-success)). See [`infrastructure.md` §5.1](design/infrastructure.md#51-s3-buckets-mediapersistentstack).

---

## Recording a new decision

When the owner settles a design question:
1. Write the outcome into the owning design page as current behaviour.
2. Add an entry here with what was decided, why, and where. Give it the next `D` number if code or docs will cite it by ID; otherwise give it a descriptive `<a id>` anchor.
3. Record what landed in that milestone's entry in [`plans/archive/progress-log.md`](../plans/archive/progress-log.md).
