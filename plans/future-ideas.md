# Future ideas

Features the owner wants kept but that aren't built. Nothing here is scheduled. Each entry says what the feature is, why it's deferred and what it would touch, so it can be picked up later without re-deriving the design. Deferring the first three was decided in [D11](../docs/decisions.md#d11) and [D12](../docs/decisions.md#d12).

---

## 1. Reply comments

The original spec asked for "nested comments". Comments are flat ([`engagement.md` §1](../docs/design/engagement.md#1-comments)) because a small group's threads are short and flat lists are simpler to render on mobile.

If added:
- `Comment` gains `parent_comment_id` (null = top level). Keep one level of nesting (replies to a top-level comment), not arbitrary depth.
- Keys can stay as they are (`C#{created_at}#{comment_id}` in the answer's partition). The client groups replies under their parent, since a thread is at most a few dozen rows.
- Soft-deleting a parent keeps its `[deleted]` placeholder so replies stay anchored. That works because soft delete already exists.
- API: optional `parentCommentId` on `POST …/comments`; validate that the parent is in the same answer and is top-level.

## 2. Comments and reactions on poll questions

Poll questions show tallies, and their voters unless the poll is anonymous. Comments and reactions attach to text answers only ([`engagement.md` §3](../docs/design/engagement.md#3-polls), [`api.md` §8](../docs/design/api.md#8-engagement-routes-comments--reactions)).

If added:
- **Poll-level discussion.** A poll has no per-user answer worth commenting on, so comments and reactions would attach to the *question*. A new partition `GROUP#{g}#NL#{c}#Q#{q}#POLL` would mirror the per-answer comment/reaction rows.
- **Routes** nested as `…/questions/{questionId}/comments` and `…/questions/{questionId}/reactions/{emoji}`, with the same check order as [`api.md` §8](../docs/design/api.md#8-engagement-routes-comments--reactions) (published, not archived, the question is a poll).

## 3. Ephemeral per-PR CI stacks

Today `e2e.yml` runs against the long-lived `dev` stack ([`environments.md` §11](../docs/development/environments.md#11-ephemeral-ci-stacks)), and `config.py` knows only `dev` and `prod`.

The design, if per-PR isolation becomes worth the cost:
1. A PR opens (or `e2e` is run manually), and the workflow assumes the deploy role via OIDC.
2. `cdk deploy --context env=ci-pr-{n} --all` creates the stacks. They reuse the persistent `dev` `AuthStack`, so Cognito isn't recreated.
3. Playwright runs against the new stack.
4. When the workflow finishes, pass or fail, `cdk destroy --context env=ci-pr-{n} --all --force` removes it.

Safety nets:
- **Sweeper Lambda**: runs daily and destroys any `ci-pr-*` stack older than 24h.
- **Budget**: the account-wide AWS Budget ([`infrastructure.md` §9](../docs/design/infrastructure.md#9-monitoringstack)) catches stranded resources.

Prerequisites: `config.py` must accept `ci-pr-*` envs, and `ApiStack` and the media stacks must be able to point at an existing user pool. Each stack costs about $0.50 and stands up and tears down in minutes.

## 4. Other deferred items (pointers)

Already designed elsewhere, listed here so this file is the one place to look:
- **Archival** of old editions: [`archival.md`](../docs/design/archival.md).
- **Inactive Cognito account cleanup**: [`archival.md` §6](../docs/design/archival.md#6-inactive-account-cleanup-separate-but-related).
- **Comment notifications** to the answer's author: [`engagement.md` §1.6](../docs/design/engagement.md#16-notifications-on-comments).
- **Unread tracking** on the newsletter list: [`notifications.md` §14](../docs/design/notifications.md#14-failure-modes--ux).
- **Offline draft background sync**, periodic prefetch and `share_target`: [`frontend.md` §14.9](../docs/design/frontend.md#149-not-built).
- **Self-hosted fonts**, for offline use and to drop the Google Fonts CSP origins: [`frontend.md` §12.1](../docs/design/frontend.md#121-content-security-policy).
- **"Hype check" banner** and **recurring-question helper text**: [`frontend.md` §14a](../docs/design/frontend.md#14a-client-derived-display-data-not-api-fields).
- **Markdown formatting toolbar** in the response editor. The editor has Write and Preview tabs only; the gap is tracked in [`PROGRESS.md`](PROGRESS.md) under Known gaps.

## 5. Check-ins (places on answers)

A member can attach a place to any text answer ("📍 Lucali, Brooklyn"). A question can also be a **check-in question**, such as "Check into a place you really loved visiting this month", whose answers lead with the place. A published check-in question shows its answers' places on a map.

**Data.**
- `Response.place` holds `{ name, lat, lng, address, provider_place_id }`. It's optional and only on text answers. It's stored exactly as the member picked it, so a published answer never changes when the provider's data does.
- `checkin: bool` goes on `CandidateQuestion`. At promotion it's copied to `LockedQuestion`, as `is_anonymous` is.
- **A check-in question stays `kind=text`.** It isn't a new `kind`, because installed PWAs run the previous release until their service worker updates. That frontend branches on `kind` in several places, some of them as `=== "text"`. Given a check-in question, it renders the answers as ordinary text answers; a new enum value would be one it doesn't know.
- **The server never requires a place**, even on a check-in question. The new editor does, by keeping Publish disabled until a place is picked. That way old clients can still publish. It also keeps the auto-publish "non-empty" rule simple: a draft with a `place` counts as non-empty ([`data-model.md` §4](../docs/design/data-model.md#4-transactional-invariants) #4a).

**API.**
- `PUT …/my-response` accepts an optional `place`, and `null` clears it. Validation: `name` is 1–120 characters, and `lat`/`lng` are in range.
- `PublishedAnswerResponse` gains `place`. The candidate, open-question and published-question responses gain `checkin`. Every change is a new field, so this is an expand-only change.
- **Rollout order:** first ship the frontend that renders places. The suggest form's "Check-in" option ships after it.

**Place search goes through the backend.**
- The route is `GET /places/search?q=&near=lat,lng`, in a new `lambda-places` crate that follows the crate template in `CLAUDE.md`. Any caller with a `userId` can use it.
- The Lambda calls the provider with IAM credentials. No search key ships in the bundle, and every search sits behind the Cognito authorizer.
- A per-route API Gateway throttle caps cost. The client waits until there are at least 3 characters and 300 ms without typing before it searches.
- **"Use my location"** asks the browser's Geolocation API only when the member taps it. The result is reverse-geocoded into suggestions for the member to pick from. Nothing is captured automatically.
- Amazon Location Service is the AWS-native choice. Its terms on storing results need checking first, because it prices results you keep differently from single-use ones.

**Display.**
- Each answer card shows the place as a chip that opens it in a maps app.
- A published check-in question shows a map above its answers, with each author's face as the marker. The members map (§6) uses the same map component.
- The leaderboard ([`frontend.md` §7.9](../docs/design/frontend.md#79-leaderboard-tab-tableaderboard)) gains a **Most places checked into** board. It needs a `places_checked_in` counter on `MemberStats` ([`data-model.md` §2.17](../docs/design/data-model.md#217-memberstats)), kept by the answer-publish transaction.

**Map rendering** (shared with §6) is the main open decision:
- **Tile source.** The browser fetches tiles itself, so tile traffic never reaches Lambda and the idle-backend principle holds. Options are Amazon Location Maps, with an API key limited to the app's origin and created in CDK, or a hosted tile provider. Either way:
  - The provider's origin is added to the CSP's `img-src`/`connect-src` ([`frontend.md` §12.1](../docs/design/frontend.md#121-content-security-policy)).
  - The map carries the provider's attribution.
  - The provider has no fixed monthly charge, and small-group usage stays inside the [D7](../docs/decisions.md#d7) budget of about $1–2 a month.
- **Renderer.** The app ships as one bundle with no lazy chunks ([`frontend.md` §14.2](../docs/design/frontend.md#142-service-worker)), so every page load carries the map library. Leaflet with raster tiles is about 40 KB gzipped. MapLibre GL, which draws vector tiles, is several times larger, and it needs its CSP build so that `worker-src` can stay `'self'`. Prefer Leaflet if the chosen tile source serves raster tiles.
- Record the choice in [`decisions.md`](../docs/decisions.md).

**Privacy.** Only the group can see a place, the same as the answer it's attached to. Uploaded photos already lose their GPS metadata during processing ([`media.md` §5.1](../docs/design/media.md#51-trigger-configuration)), so the only places an answer can carry are ones the member chose.

## 6. Member map and profile fields

A map view of the group that puts each member's face on their current city, plus the profile fields it needs.

The members list it builds on is done: Home's Members tab ([`frontend.md` §7.1](../docs/design/frontend.md#71-homepage-)). It reads `members` from `GET /groups/{groupId}`, so the map needs no new group route either.

**Current city** is a profile field, set in Settings → Profile with the place search from §5, limited to cities and towns. It's "where I live now", not a birthplace — Facebook separately offers a birthplace permission (`user_hometown`) that this feature doesn't use, to avoid the glossary collision.
- `User.current_city` holds `{ name, lat, lng, provider_place_id }`, or is absent.
- **City-level only.** The search returns only cities and towns, and the stored point is the town's centre, so the map never shows a street.
- **Opt-in.** It's unset by default. Because it lives on the User row, every group the member belongs to sees it, and the Settings copy says so. Hiding it from a single group could come later if someone asks.
- **API.** `PATCH /me` accepts `currentCity`, and `null` clears it. `UserResponse` and `MemberResponse` gain it. Both are new fields, so this is an expand-only change.

**Birthday** is a second profile field, also set in Settings → Profile and shown only on the member's own profile card (not on the members list or map — a group's superlatives already avoid singling anyone out, as the leaderboard ([`frontend.md` §7.9](../docs/design/frontend.md#79-leaderboard-tab-tableaderboard)) does).
- `User.birthday` holds `{ month, day, year }`, with `year` optional — Facebook's own `birthday` field comes back in `MM/DD/YYYY`, `MM/DD` or just `YYYY` depending on the person's Facebook privacy settings, and manual entry should accept the same three shapes rather than forcing a year nobody asked for.
- No age math anywhere in v1 (no "turns 34" banner, no sort-by-age). That can come later as its own decision once there's a reason for it.
- **API.** `PATCH /me` accepts `birthday` or `null`. `UserResponse` gains it; `MemberResponse` doesn't, since it's visible only to the member themselves.

**Map view.** Home's Members tab gets a List | Map toggle that uses the map component from §5.
- Markers are the members' avatars: the presigned `avatarUrl`, or the colored initial when there isn't one.
- Members from the same town share one marker, which spreads out into their faces when tapped. A group has at most about 50 members, so it doesn't need a clustering library.
- The map zooms to fit all the markers. Members without a current city are listed below it.
- Avatar URLs are presigned and expire. Markers should go through `useMediaRetry`, the retry policy `MediaImage` and `Avatar` use, rather than plain `<img>` tags ([`media.md` §4.4](../docs/design/media.md#44-spa-usage)).

### 6.1 Importing current city, birthday and profile picture from Facebook

Today Facebook sign-in maps only `email` and `name` ([`auth_stack.py`](../infra/opennewsletter/auth_stack.py), `scopes=["public_profile", "email"]`). Filling in current city and birthday from Facebook, where the person has them set and shares them, saves a step; either field can still be entered or changed by hand regardless of where it came from, same as the existing avatar.

- **New Facebook permissions.** `user_location` (current city) and `user_birthday`. Both need adding under the app's Authentication use case in the Meta Dashboard, the same place the just-fixed `email` permission lives — and unlike `email`/`public_profile`, Meta may require Advanced Access (business verification) before they work for people who aren't a tester/developer/admin on the app. That's a setup step to do once, out-of-band, like the rest of [`operator-setup.md`](../docs/operations/operator-setup.md); it isn't a reason not to build this, but it means the feature can land in code before it actually fills in anything in prod.
- **Attribute mapping.** `facebook_idp`'s `attribute_mapping.custom` gains entries for Facebook's own field names, the same pattern already used for Google's `email_verified` ([`auth_stack.py`](../infra/opennewsletter/auth_stack.py) lines ~122–124): `current_city: ProviderAttribute.other("location")`, `birthday: ProviderAttribute.other("birthday")`. Verify against a live Graph API call during the build, since Cognito's Facebook IdP only forwards fields the Graph API `/me` call actually returns for the scopes granted.
- **Profile picture reuses the existing avatar pipeline, not a new field.** Facebook's `picture` field needs no extra permission beyond `public_profile`. On first Facebook sign-in, if the new user has no avatar yet, the SPA fetches the larger Facebook picture (`picture.width(400)`), downloads the bytes client-side, and runs them through the ordinary `POST /avatars` upload flow ([`media.md` §11](../docs/design/media.md#11-avatars-separate-pipeline)) — exactly as if the person had picked that file themselves. No new backend route, bucket or Lambda: the existing avatar pipeline already does the work, and `lambda-image-process` doesn't know or care that the bytes came from Facebook instead of a file picker. The person can replace or remove it afterward like any avatar.
- **When it runs.** Once, right after a Facebook sign-up creates the `User` row, gated on each field being empty — it never overwrites a value the person already set (by hand or from an earlier import), and it never re-runs on a later Facebook sign-in. A Google-only member, or someone who declined these permissions in the Facebook consent screen, just sees empty fields to fill in by hand, same as today.
- **Failure is silent.** A missing permission, a Graph API miss, or a failed picture download all just leave the field empty — sign-up never fails or stalls because an optional profile field couldn't be imported.

New glossary terms when §5–§6 are built: *Check-in*, *Current city* ([`overview.md` §5](../docs/overview.md#5-glossary-use-these-terms-exactly)).

## 7. Voice clips on answers and comments

A member records a short voice clip in the app, or picks an audio file, and attaches it to a text answer or a comment. Readers play it inline. It's for the answers that are easier said than typed: a story, a laugh, a song you can't stop humming.

**Limits** (new constants in `backend/crates/shared/src/config.rs`): up to 3 clips per text answer and 1 per comment. Each clip is at most 2 minutes (`MAX_AUDIO_SECONDS = 120`) and 25 MB as uploaded (`MAX_AUDIO_BYTES`), which is enough for a 2-minute WAV picked from Files. A caption is optional and capped at 140 characters, the same as an image caption.

### 7.1 Recording UX

- **Entry point.** Two items in the "+" attach menu ([`frontend.md` §18.1](../docs/design/frontend.md#181-attachmenu)), in both the response editor and the comment composer. **Record a voice clip** starts the recorder below. **Upload audio** opens an `<input type="file" accept="audio/*">`, so a voice memo exported to Files works on iOS. If `MediaRecorder` or `getUserMedia` is missing, the menu hides **Record a voice clip** and keeps **Upload audio**.
- **Permission is asked on the first tap only.** If it's denied, an inline note says: "Microphone is blocked. Allow it in your browser settings, or upload a recording instead," with the upload link.
- **While recording**, a recorder bar replaces the composer's attachment row:
  - a pulsing red dot and the elapsed time against the cap ("0:42 / 2:00"); the timer turns coral in the last 15 seconds
  - a live level meter of about 12 bars, drawn from a Web Audio `AnalyserNode`, so the member can see the mic is picking them up
  - **Stop**, the primary button with a 48 px tap target, and **Cancel**, which discards the clip without a confirm because nothing has been uploaded yet

  Recording stops by itself at the cap, with a toast: "That's the 2-minute limit." Recording is tap to start and tap to stop, not hold to talk, because 2 minutes is too long to hold a button. A Wake Lock is held while recording where the browser supports one, because a phone that locks its screen ends the recording.
- **After Stop**, a clip card appears with:
  - play/pause, a waveform drawn from the local blob (`decodeAudioData`) and the duration
  - **Re-record** and **Remove**
  - an optional "Describe this clip" field (the caption), which is also the clip's accessible label

  The upload starts the moment recording stops, and the card shows the same uploading → processing → ready/failed states as an image tile ([`media.md` §3.3](../docs/design/media.md#33-frontend-uploader-imageuploadertsx)), with **Retry** on failure. Publishing follows the same rule as images: a clip joins the draft once it's `ready`.
- **Not losing a clip.** The recorded `Blob` stays in memory until its upload succeeds. Leaving the page with a clip that hasn't uploaded asks first. The draft mirror ([`frontend.md` §8.3](../docs/design/frontend.md#83-offline--failure)) doesn't hold audio, because it's too big for `localStorage`. An IndexedDB stash could come later.

### 7.2 Playback UX

A `VoiceClip` component goes in `AnswerCard`, below the body and above the gallery, and in `CommentList`, below the comment's text.

```
 ( ▶ )  ▂▅▇▅▃▂▆▇▅▃▂▁▃▅▇▆▄▂▁▂▄▆▅▃   0:12 / 1:04   1.5×
        "The time the tent blew into the lake"
```

- **Controls.** The round play button uses the author's avatar color. The waveform shows 48 bars, and the part already played is filled in. Tapping or dragging on the waveform seeks. The speed toggle cycles 1× → 1.5× → 2×.
- **Waveform and duration come from the API**, so the card draws at full size without downloading any audio. `<audio preload="none">` means a page with twenty clips downloads nothing until someone presses play.
- **One clip plays at a time.** Starting one pauses whichever was playing, through a small shared store.
- **Accessibility.** The waveform is a `role="slider"` with `aria-valuetext` ("12 seconds of 1 minute 4"). Space toggles play and ←/→ seek 5 seconds. The label is "Voice clip from Alex, 1 minute 4 seconds", followed by the caption when there is one.
- **An expired URL** fires the `<audio>` `error` event, which goes through `useMediaRetry` exactly as an image's load error does ([`media.md` §4.4](../docs/design/media.md#44-spa-usage)). Offline, a clip that isn't cached shows a disabled play button: "Available when you're back online."

### 7.3 Storage and processing

It's the image pipeline ([`media.md` §3](../docs/design/media.md#3-upload-flow-browser--s3)) with an audio processor in place of the image one: a presigned PUT straight to the originals bucket, an S3 trigger, a processed copy, and presigned GETs inline in API responses. Lambda is never on the bytes' path.

- **Routes** in `lambda-media`: `POST /audio-uploads`, `GET /audio-uploads/{audioId}` and `DELETE /audio-uploads/{audioId}`. They use the same `?groupId=&cycleId=` addressing ([`api.md` §9.0](../docs/design/api.md#90-addressing-an-existing-upload)), the same `purpose` (`response` | `comment`) and the same cycle-status checks as `POST /uploads` ([`api.md` §9.1](../docs/design/api.md#91-post-uploads)). They're separate routes rather than a `kind` on `/uploads`, because the response shapes differ (duration and peaks, no dimensions). The MIME allowlist is a first filter only: `audio/webm`, `audio/ogg`, `audio/mp4`, `audio/x-m4a`, `audio/aac`, `audio/mpeg`, `audio/wav`, `audio/x-wav`. Parameters such as `;codecs=opus`, which `MediaRecorder` adds, are stripped before the check.
- **An `AudioMedia` row** mirrors `ImageMedia` ([`data-model.md` §2.10](../docs/design/data-model.md#210-imagemedia)):
  - keys: `pk=GROUP#{g}#NL#{c}`, `sk=AUD#{audioId}`, `gsi1pk=USER#{u}#AUD`
  - fields: `purpose`, `mime_type`, `original_key`, `clip_key`, `status`, `bytes`, `duration_ms`, `peaks` (48 integers 0–255, about 200 bytes), `caption`, `attached_comment_id` and `error_message`, which is `AUDIO_TOO_LARGE`, `AUDIO_TOO_LONG` or `AUDIO_DECODE_FAILED`
- **Where clips attach.**
  - `Response.audio_media_ids` holds up to 3 IDs, on text answers only.
  - `Comment.audio_media_id` holds one.
  - A comment needs a body, an image or a clip ([`engagement.md` §1.3](../docs/design/engagement.md#13-validation)).
  - The auto-publish "non-empty" rule ([`data-model.md` §4](../docs/design/data-model.md#4-transactional-invariants) #4a) gains "or `audio_media_ids` non-empty", so an answer that's only a clip publishes at close.
  - Clips render as attachments, not inline markdown tokens, so the sanitizer and `urlTransform` stay as they are.
- **S3 keys.** Originals go in the existing media-originals bucket under a separate prefix, `audio-uploads/{g}/{c}/{q}/{u}/{audioId}.{ext}`, so `lambda-image-process`'s `uploads/` trigger never fires for audio. The bucket's 7-day expiry rule ([`media.md` §8.1](../docs/design/media.md#81-orphan-originals)) extends to that prefix. Processed clips go to `aud/{g}/{c}/{q}/{u}/{audioId}/clip.webm` in the processed bucket. The signing Lambdas that hold `img/*` today get `s3:GetObject` on `aud/*` too, scoped by prefix as images are.
- **`lambda-audio-process`** is a new crate laid out like `lambda-image-process`, triggered on `audio-uploads/`. Per object it:
  1. checks the object's real size against `MAX_AUDIO_BYTES`
  2. runs `ffprobe` to confirm there's an audio stream and read its duration. It never trusts the extension or MIME type, and anything over the cap (plus 1 second of slack) fails with `AUDIO_TOO_LONG`
  3. transcodes to mono Opus at 24 kbps in a WebM container: `ffmpeg -vn -map_metadata -1 -ac 1 -ar 48000 -c:a libopus -b:a 24k -vbr on -application voip -cues_to_front 1 clip.webm`. `-application voip` tunes the encoder for speech, which is what clips mostly are. `-map_metadata -1` strips tags and any location from the recording. `-cues_to_front 1` puts the seek index at the start, so the player can seek before the file has fully downloaded
  4. decodes to PCM and buckets the peak amplitude into 48 bars for the waveform
  5. puts the clip with `Cache-Control: private, max-age=5184000, immutable`, marks the row `ready` on the `status = pending` condition, then deletes the original. Failure, retry and duplicate-delivery handling are the same as images ([`media.md` §5.1](../docs/design/media.md#51-trigger-configuration))

  `ffmpeg`/`ffprobe` are static arm64 builds bundled in the Lambda zip, or in a layer. An LGPL build with `libopus` (BSD-licensed) is enough; no GPL or non-free codecs are needed. Memory is 1024 MB and the timeout 60 s; a 2-minute clip transcodes in a second or two.
- **Why Opus in WebM.** Opus is the most storage-efficient audio codec browsers play. At 24 kbps mono, speech is clear, which is roughly a third of the bitrate AAC needs for the same quality. WebM is the container Safari plays it in; Safari doesn't play Ogg at all.
  - **Browser support:** Chrome, Edge and Firefox play Opus in WebM, and so does Safari 17+. On iOS it plays from 17.4, and caniuse marks iOS fully supported from 18.4.
  - **Older devices:** `VoiceClip` checks `audio.canPlayType('audio/webm; codecs="opus"')`. Where that's empty it shows the duration and "Update your browser to play voice clips", not a broken player. If older iPhones turn out to matter, the fallback is a second AAC rendition, at roughly 3× the storage per clip.
- **Why transcode at all.** Browsers record in different formats: Chrome and Firefox produce WebM/Opus, Safari produces MP4/AAC. Picked files can be anything, including large WAVs. Serving a single format means a single playback and caching story.
  - The recorder still asks `MediaRecorder` for `audioBitsPerSecond: 32000`, so uploads start small. Its defaults are several times that.
  - Options weighed:
    - **Serving originals as-is** needs no processor, but leaves format compatibility to chance, keeps metadata and serves WAVs at full size.
    - **Pure Rust:** `symphonia` decodes well and libopus has Rust bindings, but WebM muxing, resampling and the long tail of input formats are what ffmpeg already does.
    - **MediaConvert** charges per minute of output and is far more than this needs.

  Record the choice in [`decisions.md`](../docs/decisions.md).
- **Serving.** `media-urls` gains `audio_url(key)`. A `PublishedAudioResponse { audioId, url, durationMs, peaks, caption }` is returned as `PublishedAnswerResponse.audio[]` and `CommentResponse.audio`. Both are new fields, so this is an expand-only change.
- **CSP.** Add `media-src 'self' blob: {mediaBaseUrl}`. Today `<audio>` falls back to `default-src 'self'`, which would block both S3 clips and `blob:` previews ([`frontend.md` §12.1](../docs/design/frontend.md#121-content-security-policy)). The Playwright CSP test asserts the new directive.
- **Service worker.** A `media-audio` cache, keyed by path like the image caches ([`frontend.md` §5.2](../docs/design/frontend.md#52-service-worker--caching-strategy)), with a 30-day expiry.
  - Safari always requests audio with a `Range` header, so the route needs Workbox's `RangeRequestsPlugin`, and it may store only full `200` responses, never a `206`.
  - Playback streams from the network. After the first play, the client fetches the whole object once to fill the cache.
  - `<audio crossorigin="anonymous">` makes the responses non-opaque. Bucket CORS adds `Range` to the allowed headers, and `Content-Range`, `Accept-Ranges` and `Content-Length` to the exposed ones.
- **Deletion and archival.** The `media-delete` helper ([`media.md` §8.0](../docs/design/media.md#80-explicit-deletion)) learns `AudioMedia`, with an `AUDIO_IN_USE` 409 that mirrors `IMAGE_IN_USE`. Soft-deleting a comment deletes its clip, best effort, as it does the comment's image. Archival ([`archival.md`](../docs/design/archival.md)) treats `AUD#` rows the same as `IMG#` rows.
- **Cost.** At 24 kbps, a clip is about 180 KB a minute, so a 2-minute clip is about 360 KB. A hundred clips a month adds under 40 MB of storage and a few hundred GB-seconds of Lambda, all inside the [D7](../docs/decisions.md#d7) budget.
- **Mock and demo** ([`frontend.md` §17](../docs/design/frontend.md#17-demo-mode)). `mockUploads` keeps the recorded `Blob` as a `blob:` URL and computes the peaks locally. The demo seed gains one freely licensed sample clip in `public/demo-media/`, with an entry in `CREDITS.txt`.

**Rollout.** Ship the playback renderer first and the recorder in a later release. An installed PWA on the old release shows an answer that's only a clip as an empty answer until it updates.

**No transcripts.** A member who wants their words as text can use their device's own speech-to-text in the editor. The caption covers the accessible label.

**Open questions.**
- Should the cap differ between answers (2 minutes) and comments (perhaps 1 minute)?
- iOS: test the mic permission in an installed (standalone) PWA on a real device. It has re-prompted every session in some iOS versions.

## 8. Year in review

At the end of the year, each group gets a deck of summary cards in the spirit of Spotify Wrapped: the most-reacted answer of the year, the busiest comment thread, the year's leaders and a few lighter awards. Members swipe through it like a story. Each member also gets a few personal cards about their own year. Don't call it "Wrapped" in the UI, because that's Spotify's name.

The rule from the leaderboard ([`frontend.md` §7.9](../docs/design/frontend.md#79-leaderboard-tab-tableaderboard)) holds here too: cards celebrate the top few and never rank anyone last.

### 8.1 The cards

**Group cards**, everyone sees the same ones:
- **The year in numbers:** editions published, answers, words written, photos shared, comments and reactions.
- **Answer of the year:** the answer with the most reactions, with an excerpt and a link to its edition. A runner-up or two sit underneath it.
- **The thread of the year:** the answer with the most comments (counting non-deleted ones), and how many members joined in.
- **Question of the year:** the locked question whose answers drew the most reactions and comments in total, crediting whoever suggested it unless it was anonymous.
- **The year's leaders:** year-scoped versions of the leaderboard's boards: most reactions received, most editions answered and longest streak within the year.
- **Early bird:** the member with the largest median *slack* — `response_close_at` minus the last time they touched any answer in that cycle (`Response.updated_at`, the latest value across their answers, read once the cycle is closed) — among the editions they answered ([owner decision](../docs/decisions.md#early-bird-uses-last-edit-not-first-publish), resolving the open question about this card). It deliberately uses the *last* edit, not the first draft save or first manual publish: a member who starts a draft the moment the edition opens and then comes back to flesh it out right before the deadline has almost no slack and isn't an early bird, even though something existed in their draft from the first minute. Only the edit that was actually left in place when responses closed counts. It uses the median across the member's editions this year, so one late month doesn't sink anyone, and only counts members who answered at least half the year's editions. Auto-published drafts are included, not excluded as an earlier draft of this idea assumed: `updated_at` is whenever the member actually last saved it, which can be well before `response_close_at`, unlike `published_at`, which for an auto-published draft is always `response_close_at` itself and says nothing about the member.
- **Question machine:** the member who suggested the most candidate questions, counting only ones that weren't anonymous, so the card can't unmask anyone. Unpromoted candidates still count, because promotion copies the winners into locked questions and leaves every candidate row where it was ([`lifecycle.md` §5.2](../docs/design/lifecycle.md#52-promote_and_opennl)). A second line names whose questions were promoted most often.
- **Lighter awards**, each shown only if someone qualifies:
  - *Perfect attendance:* everyone who answered every edition.
  - *The novelist:* the most words written.
  - *The photographer:* the most photos attached to answers.
  - *Biggest fan:* the most reactions given.
  - *Chatterbox:* the most comments written.
  - *Best buds:* the pair who comment on each other's answers most.
  - *The group's emoji:* the emoji used most in reactions.
  - *Closest poll:* the poll with the narrowest margin. It uses tallies only and names no one, even when the poll showed its voters ([`engagement.md` §3.5](../docs/design/engagement.md#35-anonymity)), so the recap works the same for anonymous polls.
  - Once §5 is built, *Places of the year:* a map of the year's check-ins.

**Personal cards**, only the member themselves sees them: how many editions they answered, their most-reacted answer, the emoji they got most, who reacted to them most, and any award they won. Personal cards don't compare the member to anyone else. "You answered 11 of 12 editions" is fine; "You were 9th" isn't.

**Who's eligible.** Awards go only to current members at the time the recap is generated. Group totals count everyone, including members who have left. Ties share a card.

### 8.2 Computing it once, as a snapshot

The recap is computed once by a batch job and stored, not counted at write time as the leaderboard's `MemberStats` are. It runs once a year over at most 12 editions, so reading every edition's partitions in one pass costs little, and it needs no new counters or transactions.

- **When.** A group's year is the cycles whose `cycle_id` starts with that year. The December edition publishes about a week into December ([`lifecycle.md` §4.2](../docs/design/lifecycle.md#42-default-schedule-per-group)), so `publish(nl)` for a `{yyyy}12` cycle asynchronously invokes `lambda-recap` after the status flip ([`lifecycle.md` §5.3](../docs/design/lifecycle.md#53-publishnl)). That way a slow recap never holds up the tick. The recap is skipped for a group with fewer than `RECAP_MIN_EDITIONS` published editions in the year (new constant in `config.rs`, perhaps 3), so a group that started in October waits until next year.
- **The job** reads, for each of the year's editions, its locked questions, answers, comments and reactions (the same partitions `GET …/newsletters/{cycleId}` reads, [`api.md` §5.2](../docs/design/api.md#52-get-groupsgroupidnewsletterscycleid)), plus the year's candidate pools, then computes every card in memory.
- **A `YearRecap` row:** `pk=GROUP#{g}`, `sk=RECAP#{yyyy}`, holding `cards` (the group cards), `personal` (a map from `user_id` to that member's cards), `generated_at` and `edition_count`. A 50-member group's recap is a few tens of KB, well under DynamoDB's 400 KB item limit. The Put is conditioned on `attribute_not_exists(sk)`, so a retried invocation does nothing. An admin-only script can regenerate it.
- **It's frozen.** Reactions added in January don't change the recap. Featured answers store their IDs and a short excerpt (about 200 characters) at generation time, so a card still reads correctly after archival ([`archival.md`](../docs/design/archival.md)) prunes the answer itself. The excerpt is taken from text the whole group could already read.

### 8.3 API, notification and frontend

- **API.** `GET /groups/{groupId}/recaps/{year}` in `lambda-groups`, open to any member. It returns the group cards plus the caller's own personal cards, never anyone else's. `GET /groups/{groupId}/recaps` lists the years available. Excerpts come back with presigned URLs for any featured images and avatars, as published answers do. New routes, so the change is expand-only.
- **Notification.** A new push kind, `recap_ready` ("Your group's 2026 in review is here 🎉"), with its own `NotificationPref` toggle ([`notifications.md` §4](../docs/design/notifications.md#4-notification-preferences)).
- **Frontend.** `/g/:groupId/recap/:year`, a full-screen story view:
  - Tap or swipe to move between cards, with a progress bar of segments along the top. Personal cards come last.
  - Each card is a big number or a featured answer on a bold colored background, with a short animated entrance. Under `prefers-reduced-motion` the cards just change.
  - Featured answers link to their edition.
  - A banner on the group's newsletter list links to it for the rest of December and January, and it stays reachable after that from the group menu.
- **Sharing stays inside the group.** Each card has a **Share** button that copies a link to that card (`/g/:groupId/recap/:year#card-{n}`). Like every group page, the link opens only for a signed-in member of the group, and anyone else gets the usual not-a-member screen. There's no save-as-image, no public link and no OS share sheet carrying card content, so a card never leaves the app. A shared link to a personal card opens the viewer's own personal cards, never the sharer's.
- **Mock and demo.** The demo seed gains a `YearRecap` fixture, so the story view works in `/demo` ([`frontend.md` §17](../docs/design/frontend.md#17-demo-mode)).

**Open questions.**
- Should an admin be able to switch the recap off for the group?
- Should the recap wait for the quiz (§9), so that it can include a "Quiz champion" card?

## 9. Group quiz

Once a year (or at an interval the group picks), the app writes a quiz from what members posted, and the group competes. The questions are about each other: "Where did Sam go for their birthday?", "What new hobby did Priya pick up?", "At which competition did Jo win a medal?" Members take the quiz during an open window. When it closes, the top three scores make the podium, and each question reveals the answer it came from.

A language model has to write the questions, because they come from free-text answers and comments. That makes this the first feature that sends group content to an AI model (§9.5).

**Nobody writes or sees the questions in advance, admins included.** An admin decides only two things: to generate a quiz, and when to make it available. Everyone, admins too, sees a question for the first time when they start the quiz.

### 9.1 How a quiz runs

1. **An admin generates it.** In the admin page they choose the period it covers (default: the last 12 published editions), how many questions to ask (default 15, capped by `QUIZ_MAX_QUESTIONS` in `config.rs`) and how long it stays open once it opens (default 7 days, the same as a response window). Quizzes never start on their own.
2. **Generation** runs in the background and takes a minute or two (§9.3). The admin gets a push when it's ready. The admin page then shows the quiz as **Ready** with its question count, but not the questions. If generation fails, the page shows why, and the admin can try again.
3. **The admin makes it available**, either with **Open now** or by picking a date and time for it to open. A scheduled quiz can be rescheduled, or opened early, until it opens.
4. **Open.** Members get a push ("The 2026 group quiz is open — how well do you know everyone?"). Each member takes it once: one question per screen, four options each, with answers saved locally until they press **Submit**. Once submitted, answers can't be changed. Nobody sees the correct answers or any scores while the quiz is open, so the answers can't be passed around.
5. **Close.** At `close_at` the tick grades every attempt and closes the quiz. Members get a push with the results.
6. **Results.** A podium shows 1st, 2nd and 3rd. Ties share a place. Each member also sees their own score ("12 / 15") and goes through each question: what they picked, the right answer, and a link to the answer it came from. As with the leaderboard, there's no full ranking and nobody is shown in last place.

**Scoring.**
**Keep it light.** The quiz is for fun, not a serious contest, so scoring is deliberately simple:
- **One point per correct answer.** Every question counts for everyone, including the ones about yourself.
- **Questions are spread evenly over subjects:** each member with enough material is the subject of about the same number of questions, so the quiz covers the whole group.
- **Ties share a place.** If two members both get 13, both are first.
- **A bad question is part of the fun.** There's no flagging or voiding. If the model asks something odd, the group can laugh about it in the results.
- **Admins play like everyone else** and can make the podium. They haven't seen the questions either.
- Anyone in the group can play, including members who joined recently or posted nothing.

### 9.2 What questions are made from

- **Text answers** published in the chosen period.
- **Comments** on those answers, leaving out soft-deleted ones. A comment's author is the subject of any question made from it. Comments are sent with the answer they reply to, so the model can tell a fact ("I ran my first marathon last week!") from a joke that only makes sense in the thread.
- **Not anonymous poll votes.** An anonymous poll promises totals only ([`engagement.md` §3.5](../docs/design/engagement.md#35-anonymity)), so a question can never say how one member voted on it. A poll that showed its voters is fair game ("Who picked Lake 22?"). Questions about a poll's group-wide result ("What did most of the group pick for best pizza?") are allowed.
- **Every current member's posts are used.** There's no opt-out (§9.5).
- **Question styles**, mixed:
  - *About a member:* "Where did Sam go for their birthday?", with four places as options.
  - *Who did it:* "Who picked up pottery this year?", with four members as options.
  - Wrong options should be plausible, ideally drawn from other members' real answers to similar questions, so they can't be guessed.
- **Topics to avoid**, stated in the prompt: health, grief, relationships ending, money, work trouble, and anything the author framed as private or sad. No person reads the questions before they go out, so this instruction and the validation in §9.3 are the only filters.

### 9.3 Generation

- **Amazon Bedrock, running Claude.** It's AWS-native, so `lambda-quiz-gen` calls it with IAM credentials and there's no API key to manage. Group content stays inside the AWS account that already stores it, and Bedrock doesn't use prompts or outputs for training. CDK grants `bedrock:InvokeModel` on the one model or inference profile chosen, and the model's access has to be enabled in the account first. Record the provider and model in [`decisions.md`](../docs/decisions.md).
- **`lambda-quiz-gen`** is invoked asynchronously by the generate route. It:
  1. reads the period's locked questions, published text answers and their comments
  2. labels each member with a short alias (`M1`, `M2`…) in place of their name, and keeps the mapping in memory. For each answer the model sees the question prompt, the author's alias, the answer text and its comments with their authors' aliases, and nothing else: no email addresses, no user IDs
  3. makes a single Converse call with a JSON output schema. It asks for about 1.5 times the number of questions wanted, so validation has spares. For each question it asks for the prompt, four options, the correct option, the subject's alias, the source (an answer's index, or a comment's index within it) and a **verbatim quote** from that source supporting the correct option
  4. validates every question and drops any that fail (below)
  5. picks the final set, spreading it evenly across subjects, and stores it with `status = ready`

  A year for a 30-member group is about 100k words of answers, plus its comments, which fits in one call. A group with more material is trimmed oldest-first to a token budget (`QUIZ_INPUT_TOKEN_BUDGET`).
- **Validation is the guard against made-up facts**, and with no human review it's the only one. A question is kept only if:
  - its source exists and was written by the subject: a published answer in the period, or a non-deleted comment on one
  - the quote appears exactly in that answer's body or in the comment's body, after whitespace is normalized
  - its four options are distinct and the correct option is one of them
  - for a "who" question, every option is a current member

  If fewer questions than `QUIZ_MIN_QUESTIONS` survive, the job retries once, then marks the quiz `failed` with a reason the admin can see.
- **Cost.** One call of about 100–150k input tokens and a few thousand output tokens per quiz, once a year. Check Bedrock's on-demand pricing for the chosen model when it's picked; it should be well inside the [D7](../docs/decisions.md#d7) budget at one quiz per group per year, but confirm that before allowing quarterly quizzes.

### 9.4 Data, API and frontend

**Rows.**
- **`Quiz`:** `pk=GROUP#{g}`, `sk=QUIZ#{quiz_id}`. It holds:
  - `status`: `generating` | `ready` | `open` | `closed` | `failed`
  - the period's first and last `cycle_id`, `question_count`, `open_days`, `open_at` (set when the admin schedules it), `opened_at` and `close_at`
  - `created_by`, `opened_by`, `model_id` and `failure_reason`

  A scheduled quiz gets `gsi2pk=QUIZ_STATUS#ready` and `gsi2sk={open_at}#{g}#{quiz_id}`. An open one gets `gsi2pk=QUIZ_STATUS#open` and `gsi2sk={close_at}#{g}#{quiz_id}`. That way `lambda-cycle-tick` finds quizzes due to open or close the way it finds cycles ([`lifecycle.md` §5.1](../docs/design/lifecycle.md#51-algorithm)). Opening sets `close_at = opened_at + open_days`, conditioned on `status = ready`, so **Open now** and a scheduled opening can't both happen. The tick's existing queries use `gsi2pk=NL_STATUS#…`, so these rows don't show up in them.
- **`QuizQuestion`:** `pk=GROUP#{g}#QUIZ#{quiz_id}`, `sk=QQ#{question_id}`. It holds `display_order`, `style`, `prompt`, `options`, `correct_option`, `subject_user_id`, `source` (cycle, question and answer IDs, plus the comment ID when the question came from a comment) and `source_quote`.
- **`QuizAttempt`:** same partition, `sk=ATT#{user_id}`. It holds `choices`, `submitted_at`, and after close `correct` and `place`. The Put is conditioned on `attribute_not_exists(sk)`, so a member gets one attempt, and on the Quiz row's `status = open` and `close_at > now` through a ConditionCheck.
- **Closing** follows the same pattern as `publish(nl)`: grade each attempt with its own update, then flip the Quiz to `closed` conditioned on `status = open`. A crash partway through leaves it `open`, and the next tick redoes the grading. Places are computed after the flip, from the graded attempts.

**API** (a new `lambda-quiz` crate following the crate template in `CLAUDE.md`):
- Admin: `POST /groups/{groupId}/quizzes` to generate one (or retry a failed one), and `POST …/quizzes/{quizId}/open` with an optional `openAt`, which opens it now or schedules it. A scheduled quiz can be posted to again to reschedule it.
- Any member: `GET /groups/{groupId}/quizzes` to list them, `GET …/quizzes/{quizId}`, and `PUT …/quizzes/{quizId}/my-attempt` to submit.
- **No route returns a question before the quiz is open, for any caller, admins included.** Before it opens, `GET …/quizzes/{quizId}` returns only its status, period, question count and opening time. While it's open, it returns the questions and options but never `correct_option`, `subject_user_id` or `source_quote`. Nothing in the response tells a caller which questions are about them. Once it's closed, the response adds the answers, sources, the caller's own result and the podium. Tests assert both of those for an admin caller as well as a member.
- All routes are new, so the change is expand-only.

**Notifications.** New push kinds `quiz_ready` (to the admin who generated it), `quiz_open`, `quiz_closing` (24 hours before close, to members who haven't submitted) and `quiz_results`, with one `NotificationPref` toggle covering the member-facing three.

**Frontend.**
- `/g/:groupId/quiz/:quizId`: an intro card, one question per screen with large tap targets and a progress bar, and a summary to check before **Submit**. A half-finished attempt is kept in `localStorage` so leaving the page doesn't lose it.
- After close, the same route shows the podium with avatars, then the question-by-question review.
- The admin page's **Quiz** card has the generate form, then the quiz's status (generating, ready, scheduled, open, closed or failed), with **Open now**, **Schedule** and, after a failure, **Try again**. It never shows the questions.
- **Mock and demo.** The demo seed gains a closed quiz with results and an open one to take. The demo never calls Bedrock.

### 9.5 Privacy

Until now, members' answers and comments have only ever been read by the group, and AWS stores them. A quiz sends a year of them to a model. Bedrock keeps that inside AWS and doesn't train on it, which is a strong reason to choose it, but it's still a new use of what members wrote, and members wrote it for each other, not for a quiz generator.

- **Consent is up to the admin.** There's no group setting and no member opt-out. It's the admin's job to make sure the group is happy for their posts to be used before they generate a quiz. To make that easy, the generate form says what will be sent: "Questions are written by an AI model (Claude, on Amazon Bedrock) from everyone's published answers and comments in this period. Nothing is used to train the model." It also links to a short explanation the admin can pass on to the group.
- **Minimum data.** The model sees aliases, prompts, answer text and comment text only. No images, names or emails are sent. Calls aren't logged with their payloads: CloudWatch logs record token counts and timing only.

Record the provider choice and the no-opt-out rule in [`decisions.md`](../docs/decisions.md).

**Open questions.**
- Should images be used later ("Whose photo is this?")? That would send images to the model.
- Should quarterly or half-yearly quizzes be allowed, or is once a year special enough?

New glossary terms when §8–§9 are built: *Year in review*, *Quiz* ([`overview.md` §5](../docs/overview.md#5-glossary-use-these-terms-exactly)).

## 10. Dark mode

A dark theme, switched from the account menu and saved on the member's profile, so it follows them to every device. Settings also offers **System**, which follows the OS or browser setting and switches live when that changes.

### 10.1 UX

- **Account menu.** A **Dark mode** switch sits between Settings and Sign out, as a `role="menuitemcheckbox"` with `aria-checked`. It shows the theme currently on screen. Flipping it saves an explicit `dark` or `light`, so a member following the system who flips it stops following the system. The menu stays open after a flip, so the member sees the change happen.
  - While the preference is `system`, a muted second line reads "Following system". Choosing **System** again is done in Settings, which keeps the menu to one control.
- **Settings → Appearance**, a new card above Notifications. It has a three-way segmented control: **Light**, **Dark**, **System**, as a `radiogroup`. A line under it says "System matches your device's light or dark setting."
- **The default is `system`.** A member who never touches it gets dark mode exactly when their device is dark.
- **The change applies at once**, before the save returns. If the save fails, the theme stays as picked on this device, and a toast says "Couldn't save your theme. It'll apply on this device only." The next load uses whatever the server holds.

### 10.2 Storage and API

- **`User.theme`**: `light` | `dark` | `system`. A missing value reads as `system`, so existing users need no backfill.
- **API.** `PATCH /me` accepts `theme`, validated against a new `ThemePreference` enum in `shared/openapi.yaml`, and `UserResponse` gains it ([`api.md` §2.3](../docs/design/api.md#23-patch-me)). Both are new fields, so this is an expand-only change.
- **Rollout order: backend first.** `PatchMeRequest` has `additionalProperties: false`, so the current backend answers a `theme` field with `VALIDATION_FAILED`. The backend that accepts it must be deployed before the frontend that sends it. An old frontend simply ignores the new `UserResponse` field.
- **A local copy for first paint.** `GET /me` arrives after the first render, so a member who chose dark would see a flash of light on every load. The client therefore keeps the last-known preference in `localStorage` (`theme`) and rewrites it whenever `useMe` returns or the member changes it. The server is the source of truth; the local copy is only a cache.
- **Before sign-in and before an invite is redeemed** (`/config` has `userId: null`, so there's no User row, [`frontend.md` §7.6](../docs/design/frontend.md#76-settingspage)), the local copy applies, or `system` when there isn't one. The join page and the auth callback look right that way.
- **Demo mode** ([`frontend.md` §17](../docs/design/frontend.md#17-demo-mode)): the mock transport's `PATCH /me` keeps the value in memory like the rest of the demo profile, and the local copy keeps it across reloads.

### 10.3 Applying the theme

- **Tailwind `darkMode: "class"`**, with `dark` on `<html>`. A small `state/theme.ts` store turns the preference into the effective theme. For `system` it listens to `matchMedia("(prefers-color-scheme: dark)")`'s `change` event, so the app follows the OS live.
- **The first-paint script.** A tiny `public/theme-init.js`, loaded with a plain blocking `<script src>` in `<head>`, reads the local copy and the media query and sets the class before anything renders. It has to be a file, because the CSP's `script-src 'self'` forbids inline scripts ([`frontend.md` §12.1](../docs/design/frontend.md#121-content-security-policy)). It also needs to be in the service worker's precache, so it loads offline.
- **`color-scheme`** is set on `<html>` to match, so native controls, scrollbars and autofill take the theme too.
- **Browser chrome.** `index.html` gets two `<meta name="theme-color">` tags, one for each `prefers-color-scheme` media query. When the member's choice differs from the system, `state/theme.ts` overrides the meta's `content`. The manifest's `theme_color` and `background_color` ([`frontend.md` §5.1](../docs/design/frontend.md#51-manifest)) stay light: the manifest takes only one value, and they only color the splash screen of an installed PWA.

### 10.4 The color work

This is most of the job. Today's palette is fixed hex values in `tailwind.config.ts`, with no CSS variables and no `dark:` styles anywhere in `src/`.

- **Move the tokens to CSS variables.** Each color in `theme.extend.colors` becomes `rgb(var(--ink) / <alpha-value>)`, so opacity modifiers such as `bg-ink/5` and `bg-mist/90` keep working. `:root` holds the light values and `.dark` the dark ones. Components then need no `dark:` classes for the shared tokens.
- **Dark values to choose:**
  - the neutrals (`cream`, `mist`, `surface`, `line`, `ink`, `inkmuted`): dark grey surfaces with a slight warm or violet tint, so it stays the same app rather than becoming generic grey
  - the pastels (`lavender`, `blush`, and the `phase.*` tints): deep, low-saturation versions, so status pills and tinted cards still read as the same phase
  - the accents (`coral`, `grape`, `mint`, `sky`, `sun`, `peach`): mostly unchanged, but each checked for WCAG AA contrast against the dark surface, with lighter variants where a color fails
- **Classes that bypass the tokens** need converting first: about 50 `bg-white`, which become `bg-surface`, plus a few `bg-white/60`, `ring-white` and one `from-slate-600`. `text-white` on accent buttons stays. `bg-ink` and `text-cream` used as an inverted pair, such as the primary button, need a deliberate dark-mode look rather than a straight swap.
- **Shadows.** The `soft`, `card` and `pop` shadows barely show on a dark background. In dark mode cards rely on a `line` border and a slightly lighter surface for depth.
- **Also covered:** the hand-written markdown prose ruleset in `styles/tailwind.css` ([`frontend.md` §4.3](../docs/design/frontend.md#43-typography)), the avatar fallback colors, `ConfirmDialog` and toast backdrops, and the `animate-pulse` loading skeletons.
- **Untouched:** uploaded photos and avatars aren't dimmed or filtered. Push notifications are drawn by the OS.

### 10.5 Tests and rollout

- **Unit tests:** the store resolves `system` from the media query and follows its `change` event. The account-menu switch and the Settings control both send `PATCH /me` and update `<html>`. The local copy is written on load and on change.
- **Playwright:** the demo project runs once with `colorScheme: "dark"` and once with an explicit `dark` preference. It checks there's no flash of light on reload, measured as the `dark` class being present at `DOMContentLoaded`. An axe contrast pass runs on the main pages in dark mode.
- **Rollout:**
  1. The backend field ships.
  2. The token refactor ships with light values only. It should change nothing visible, which makes it easy to review on its own.
  3. The dark palette, the first-paint script, the menu switch and the Settings card ship together.
- **Docs to update when it's built:**
  - [`frontend.md` §4.2](../docs/design/frontend.md#42-theming), which says the app is light-only with fixed hex tokens. Rewrite it for the CSS-variable tokens, the `dark` class and `state/theme.ts`, and drop its link to this section.
  - [`frontend.md` §7.6](../docs/design/frontend.md#76-settingspage), for the Appearance card.
  - [`frontend.md` §12.1](../docs/design/frontend.md#121-content-security-policy), for the first-paint script.
  - [`api.md` §2.3](../docs/design/api.md#23-patch-me), for the `theme` field.
  - [`data-model.md` §2.1](../docs/design/data-model.md#21-user), for `User.theme`.

**Open questions.**
- How should the hero gradients (`from-lavender … to-blush`) and the edition-phase colors look in the dark? This needs a design pass with real screenshots, not just token values.
- Should the accent colors move to slightly lighter variants in dark mode across the board, or only where a contrast check fails?

## 11. Group-chosen frequency, deadline extensions, skips and pauses

Each group's admins choose how often the group's newsletter comes out, from weekly to once a year. A once-a-year newsletter works like a Christmas card: one edition each December that catches everyone up on the year. Admins also get three controls over the schedule:
- **Extend the deadline** of the open edition by 24 hours at a time.
- **Skip** the next edition.
- **Pause** future editions until they resume them.

### 11.1 Where things stand

- **The cadence is set per deployment.** Two Lambda environment variables set it, `CYCLE_FREQUENCY` (`monthly` or `weekly`) and `CYCLE_WEEKLY_START` (default `sun 21:00`, in each group's timezone) ([`lifecycle.md` §13](../docs/design/lifecycle.md#13-cycle-cadence), [decision](../docs/decisions.md#cycle-cadence)). Only `lambda-cycle-tick` reads it to schedule cycles, and `lambda-groups` reads it to cap the response window and serve `GET /config`'s `cycleCadence`.
- **Where the values come from.** `infra/opennewsletter/config.py` defaults them by environment: weekly for dev and monthly for prod. A same-named key in `.env.local`, or in the environment at `cdk synth`, overrides the default. `deploy.yml` and `release.yml` pass neither variable, so a CI deploy always gets the defaults. Changing a CI-deployed environment means changing `config.py` or adding the variables to the workflow.
- **A live deployment can switch cadence without a migration** ([`lifecycle.md` §13.2](../docs/design/lifecycle.md#132-cycle-ids-across-a-cadence-change)):
  - Monthly `yyyymm` and weekly `yyyymmdd` cycle IDs sort correctly together.
  - The switch takes effect at the next successor, so the cycle that's already scheduled keeps its dates.
  - A stored window above the new cap is capped when the next cycle is scheduled.
- **Group admins can't change the cadence.** They can change `questionsPerCycle`, `votesPerUserPerCycle`, `responseWindowDays` (up to 28 days monthly, 7 weekly) and `timezone`. Under [D10](../docs/decisions.md#d10), those changes apply from the next cycle created, and nothing moves a cycle that's already scheduled.
- **Admins have no manual controls over a cycle at all** ([`lifecycle.md` §7](../docs/design/lifecycle.md#7-manual-admin-overrides)): no early publish, no skip and no cancel. The only exception is the dev-only deadline rewind ([`api.md` §11a.1](../docs/design/api.md#11a1-post-admindevtickcycle)).

### 11.2 Frequencies

| Frequency | Opens | Cycle ID | Max `responseWindowDays` |
|---|---|---|---|
| Weekly (the minimum) | a weekday and time the admin picks | `yyyymmdd` | 7 |
| Every 2 weeks | the same | `yyyymmdd` | 14 |
| Monthly | 00:00 on the 1st | `yyyymm` | 28 |
| Every 3 months | 00:00 on the 1st of an anchor month | `yyyymm` | 28 |
| Every 6 months | the same | `yyyymm` | 28 |
| Yearly (the maximum) | 00:00 on the 1st of the anchor month, e.g. December | `yyyymm` | 28 |

- **Group settings.** `cycleSettings` gains:
  - `frequency`
  - `weeklyStart` (a weekday and time), used for weekly and every-2-weeks groups
  - `anchorMonth` (1–12), used for every-3-months, every-6-months and yearly groups. For example, an `anchorMonth` of 12 on a yearly group gives one edition each December, and an `anchorMonth` of 3 on an every-3-months group opens in March, June, September and December.
- **Deployment default.** `CYCLE_FREQUENCY` and `CYCLE_WEEKLY_START` stay, as the default for new groups and for any group that hasn't stored a frequency. Dev stays weekly without any group setting changes, and existing rows need no backfill.
- **Successors.** A successor is always one period after the current cycle's ID. That's the same anchoring rule as today ([`lifecycle.md` §5.4](../docs/design/lifecycle.md#54-create_next_voting_cyclegroup-after)), with the period taken from the group instead of the deployment. The `responseCloseAt` floor from [`lifecycle.md` §13.1](../docs/design/lifecycle.md#131-weekly-schedule) applies to every frequency: a cycle never opens before the one before it closes.
- **Cycle IDs stay sortable dates.** Week-based frequencies use the open date (`yyyymmdd`) and month-based ones the open month (`yyyymm`). Mixed formats already sort chronologically. Two cycles can't share an ID, because the shortest period, a week, is longer than a day and every month-based period is at least a month. `CycleCadence::from_env` becomes `CycleCadence::for_group(group, deployment_default)`, and everything that schedules a cycle takes the group's cadence.
- **Labels and wording come from the cycle, not the deployment.**
  - Each new Newsletter row stores its own `frequency`, and `NewsletterResponse` returns it. A group that changes frequency then still labels its past editions correctly.
  - Week-based editions are labelled by publication date ("Nov 15, 2026") and monthly ones by month ("October 2026"). The longer frequencies are labelled by the month and year they open ("December 2026").
  - Copy that today says "this month's" or "this week's" says "this edition's" for every frequency except weekly and monthly.
  - Push wording ([`notifications.md` §5.1](../docs/design/notifications.md#51-per-kind-copy)) reads the cycle's stored `frequency`, falling back to its ID's format for older rows.
  - `GET /config`'s `cycleCadence` stays, as the deployment default, so older frontends keep working.

### 11.3 The schedule controls

All three need an admin, work through new routes in `lambda-groups` or `lambda-newsletters`, and send the group a push, under the existing cycle-open preference.

**Extend the deadline (+24 hours).** On an `open` edition whose `responseCloseAt` is still in the future, **Extend by a day** moves `responseCloseAt` one calendar day later in the group's timezone. That keeps its wall-clock time across a DST change ([`lifecycle.md` §4.2](../docs/design/lifecycle.md#42-default-schedule-per-group)). The admin can press it again for another day.
- **It's one conditioned update.** The update sets `responseCloseAt`, `nextTransitionAt` and `gsi2sk`, and increments `deadline_extended_days`, conditioned on `status = open` and `response_close_at = :seen`. Two admins pressing it at once therefore extend by one day, not two, and a close that has already passed can't be revived. Answer saves and the auto-publish sweep already read `responseCloseAt` inside their own transactions ([`lifecycle.md` §8](../docs/design/lifecycle.md#8-race-conditions-and-idempotency)), so they follow the new deadline without changes.
- **The cap.** Extensions are capped in total at `MAX_DEADLINE_EXTENSION_DAYS` (new in `config.rs`) or half the period, whichever is smaller: 3 days for a weekly group, perhaps 7 for the others.
- **It can push the next edition back.** If the new close lands after the next edition's scheduled open, which it always does for a weekly group with a 7-day window, that edition's `responseOpenAt`/`voteWindowCloseAt` move to the new close in the same transaction, conditioned on it still being `voting`. Its `responseCloseAt` stays put, so it loses that much of its window, and the cycle after it is back on the normal schedule. Shifting the whole next edition instead would cascade: its later close would collide with the edition after it, and the `responseCloseAt` floor would then skip a whole week. The button warns about this ("This also opens the next edition a day later, so it has one day less").
- **Reminders fire again.** Deadline reminders are claimed once per offset (`NOTIFIED#CLOSE#{offset_hours}`, [`data-model.md` §2.15](../docs/design/data-model.md#215-counters-and-idempotency-markers)). So the extension deletes the markers whose reminder time is now in the future again, in the same transaction. The extension's push says when answers are now due.
- **The edition records it.** The open and published edition shows "Deadline extended by n days."

**Skip the next edition.** While the next edition is still `voting`, **Skip** moves it one period later. A skipped December becomes January, and the candidates and votes carry over. The open edition can't be skipped, because members may already have answered it; the admin can extend it instead. Skipping again moves the edition another period later.

**Pause and resume.**
- **Pausing** sets `Group.paused_at`/`paused_by` and takes the next edition off the schedule. Any `open` edition still publishes on its date, because answers may already be in. Members can keep suggesting and voting, so the pool is ready when the group resumes, and the Upcoming page says "Paused by an admin, no edition is scheduled."
- **Resuming** schedules the next edition for the first slot strictly after now under the group's frequency, the same rule as a group's first cycle ([`lifecycle.md` §4.2](../docs/design/lifecycle.md#42-default-schedule-per-group)).
- **A paused `voting` row stays in GSI2,** under a far-future sentinel `gsi2sk`, the same way terminal states are kept there. Removing it would make the successor repair ([`lifecycle.md` §5.4](../docs/design/lifecycle.md#54-create_next_voting_cyclegroup-after)) treat the group as missing its next cycle and create a second one.
- **A successor created while the group is paused** is written unscheduled the same way. `create_next_voting_cycle` checks `paused_at` with a ConditionCheck on the group in its transaction, so a pause racing a promotion can't leave an edition scheduled.

### 11.4 Moving the next edition: the main design problem

Skip, resume and a frequency change all move the scheduled `voting` cycle to a new period. That's harder than it sounds, because today a cycle's ID *is* its period:
- The successor is anchored on the ID ([`lifecycle.md` §5.4](../docs/design/lifecycle.md#54-create_next_voting_cyclegroup-after)).
- The current-cycle lookup and newest-first lists rely on IDs sorting in date order.

If the cycle kept its ID and only changed its dates, the next successor would be computed from the stale ID. Moving it *earlier* would break the sort order: a yearly group's `202712` changed to weekly opens on Nov 22, 2026, and its successor `20261129` would sort before it.

**Recommendation: re-key the Newsletter row, and leave the candidate pool where it is.**
- **The move is one transaction:** Put a Newsletter row under the new period's ID, and Delete the old row, conditioned on `status = voting`.
- **The new row points at the existing pool.** Candidates, votes and vote tallies live in the cycle's partition (`GROUP#{g}#CYCLE#{c}`, [`data-model.md` §2.6](../docs/design/data-model.md#26-candidate-question-in-voting-pool)), so the new row carries `candidate_pool_cycle_id`, the old ID. Everything that reads or writes candidates for a cycle uses `candidate_pool_cycle_id`, defaulting to `cycle_id` when it's absent. That leaves nothing to copy: no candidate, vote or tally rows move, and there's no window where some have moved and some haven't.
- **Clients notice nothing.** The candidate routes (`/groups/{groupId}/candidate-questions`) resolve the current `voting` cycle on the server and take no cycle ID. A vote in flight against the old row fails with `CYCLE_NOT_VOTING`, and the client refetches.
- **Promotion reads the pool by `candidate_pool_cycle_id` too** ([`lifecycle.md` §5.2](../docs/design/lifecycle.md#52-promote_and_opennl)). The locked questions go under the new cycle's ID as usual.

That keeps every existing invariant: IDs remain period dates, IDs sort chronologically, and the successor stays anchored on the ID.

### 11.5 Changing the frequency

A frequency change can't wait for D10's "next new cycle". A yearly group switching to monthly would otherwise wait up to a year, because the cycle already scheduled stays as stored. So saving a new frequency re-keys the scheduled `voting` cycle (§11.4) into the first slot under the new frequency, at or after the `open` edition's close. Any open edition is untouched. The settings form shows the new date before the admin saves ("The next edition will open Sun Nov 22, 9pm").

This is a deliberate exception to D10, and it needs the owner's sign-off. D10 is about *passive* setting saves moving dates members were told. Frequency, skip and pause are explicit actions with a confirmation, and each one sends a push. Record it in [`decisions.md`](../docs/decisions.md) by amending D10. A window that's too long for the new frequency is capped by the existing rule ([`lifecycle.md` §13.3](../docs/design/lifecycle.md#133-window-limits-and-overlap)).

### 11.6 API, frontend and rollout

- **API.** All of these are additive:
  - `PATCH /groups/{g}` takes the new `cycleSettings` fields.
  - New routes: `POST …/newsletters/{cycleId}/extend-deadline`, `POST …/newsletters/{cycleId}/skip`, `POST /groups/{g}/pause` and `POST /groups/{g}/resume`, each admin-only.
  - `GroupResponse` gains `pausedAt`, and `NewsletterResponse` gains `frequency` and `deadlineExtendedDays`.
  - `PatchGroupRequest` has `additionalProperties: false`, so **the backend ships first**: the current backend rejects the new fields.
- **Frontend.**
  - The admin page's cycle card gains a frequency picker that shows only the fields that frequency needs, plus a live "Next edition opens …" preview.
  - Next to the settings: **Extend by a day** on the open edition, **Skip next edition** and **Pause**/**Resume**, each behind a `ConfirmDialog` that states the new dates.
  - Edition labels and copy follow the cycle's own `frequency` (§11.2).
- **Tests.**
  - Successor scheduling for each frequency, including the 1st of an anchor month across DST.
  - Two admins extending at once.
  - An extension that pushes the next edition back.
  - Skip, and pause then resume, around a promotion race.
  - A frequency change that moves the next edition earlier.
  - Votes and promotion through `candidate_pool_cycle_id`.
  - Reminders firing again after an extension.

**Knock-on effects.**
- Year in review (§8) assumes at most 12 editions a year and selects a year's editions by `cycle_id` prefix. Weekly groups have 52 editions and yearly groups have 1. Select by `publishedAt` instead, and let `RECAP_MIN_EDITIONS` depend on the frequency.
- The leaderboard's streaks count editions, so they read as weeks for a weekly group and years for a yearly one. That's fine as is.

**Docs to update when it's built:**
- [`lifecycle.md`](../docs/design/lifecycle.md): §1–§2 for the paused state; §5.4 and §13, with §13 rewritten for per-group cadence; and §7 for the new admin controls.
- [`data-model.md`](../docs/design/data-model.md): §2.3 Group and §2.5 Newsletter for the new fields and `candidate_pool_cycle_id`.
- [`api.md`](../docs/design/api.md): the new routes and fields.
- [`frontend.md`](../docs/design/frontend.md): the admin page and edition labels.
- [`notifications.md`](../docs/design/notifications.md): the new pushes and how reminders fire again after an extension.
- D10 and the cycle-cadence decision in [`decisions.md`](../docs/decisions.md).

**Open questions.**
- Should a yearly group pick the day as well as the month, so it can open on, say, Dec 1 and close before Christmas?
- Should yearly and every-6-months groups get a heads-up push a week before the edition opens, since members will have forgotten it exists?
- Should pausing also freeze suggestions and voting, or should the pool keep growing while the group is paused, as proposed?
- Should members other than admins be able to request an extension, for example with a "Need more time?" button that notifies the admins?

---

## 12. Invite-only accounts, enforced at sign-up

The app tells people it's invite-only: Home, `/signin` and `/join` all say "You can't create an account without an invite code from a group" ([`frontend.md` §6.8](../docs/design/frontend.md#78-joinpage-joincode)). Cognito doesn't enforce it. These are two independent ways to back the promise up: §12.2 rejects sign-ups without an invite, and §12.3 deletes accounts that never redeem one. Either can ship alone.

### 12.1 Where things stand

- The `PreSignUp` trigger auto-confirms every federated sign-up. The invite code never reaches Cognito: it travels in the browser's OIDC state and is redeemed only after the user holds a JWT ([`auth.md` §3](../docs/design/auth.md#3-presignup-lambda)).
- The app's own account, the `COGNITO_SUB#{sub}` lookup and the `User` row, is created at the first redemption ([`auth.md` §4.2](../docs/design/auth.md#42-algorithm)).
- So anyone with a Google or Facebook account gets a Cognito user and a JWT. That account can't see any group's data, but its API calls still run Lambdas (open question 3 in [`PROGRESS.md`](PROGRESS.md)). Such accounts also pile up in the user pool and count as Cognito monthly active users.

### 12.2 Reject sign-ups without an invite

`PreSignUp` can't see the code, but it does receive the email address the IdP sent (`request.userAttributes.email`). It would allow a new account only if a pending invite is bound to that email.

- **Lookup.** Each email-bound invite also writes `pk = INVITE_EMAIL#{lowercased email}`, `sk = INVITE#{code}`, with a TTL at the invite's expiry. Consuming or revoking the invite deletes that row in the same transaction. This adds an item rather than a third GSI.
- **Rejecting.** On `PreSignUp_ExternalProvider` with no matching row, the trigger throws. Cognito doesn't create the user, and redirects to `/auth/callback` with an `error_description` beginning "PreSignUp failed with error". `AuthCallbackPage` turns that into a "You need an invite to sign up" screen with a link to `/join`.
- **Scope.** `PreSignUp` runs only when Cognito creates a user, so existing users are unaffected. That includes joining more groups through open invite links.
- **Infra.** The trigger needs read access to the table, and has to answer within Cognito's 5-second trigger timeout, so a cold start lands on the sign-up path.

Trade-offs for the owner to decide:
- **Every invite for someone new must be bound to an email.** Open "anyone with this link" invites would only work for people who already have an account. The admin Invites tab would need an email field, required for newcomers.
- **Facebook.** Facebook doesn't send `email_verified`, and redeeming a bound invite requires a Google-verified email ([D5](../docs/decisions.md#d5)). A Facebook newcomer would pass `PreSignUp` and then fail redemption with `INVITE_EMAIL_MISMATCH`. A Facebook account may also have no email at all. So new users become Google-only unless D5 is relaxed.
- **A different address.** Someone signing in with a Google account other than the invited one is turned away and has to ask for an invite to that address.
- Matching an unverified email at sign-up is acceptable for this gate. Passing it only creates an inert account, and redemption still checks properly.

Alternatives considered:
- A pre-token-generation trigger that refuses tokens. The Cognito user already exists by then.
- An unauthenticated "check this code" endpoint before sign-in. It breaks the idle-backend principle, and the check still couldn't be tied to Cognito creating the user.
- Passing the code to `PreSignUp` as `clientMetadata`. The OAuth redirect flow doesn't forward it ([`auth.md` §3.1](../docs/design/auth.md#31-role)).

### 12.3 Delete accounts that don't redeem an invite within 24 hours

This limits how many inert accounts can exist, rather than preventing them: someone deleted can sign in again and get another 24 hours. It needs no change to invites, so it's the cheaper of the two. It's the cleanup job of [`archival.md` §6](../docs/design/archival.md#6-inactive-account-cleanup-separate-but-related), with a 24-hour threshold.

- **The sweep.** An hourly scheduled Lambda, on EventBridge like the cycle and notify ticks, pages through Cognito `ListUsers`. Each user created more than 24 hours ago with no `COGNITO_SUB#{sub}` row is deleted with `AdminDeleteUser`. With an hourly run, deletion lands 24–25 hours after sign-up.
- **Who's kept.** Anyone who has ever redeemed an invite has the lookup row and is kept, even after leaving every group. The dev scripts (`bootstrap_admin.py`, `seed_dev_data.py`) write the row for the users they create. A Cognito user made by hand without it would be swept.
- **The prod bootstrap admin** creates their Cognito user by signing in with Google, then redeems a bound invite ([`auth.md` §9.1a](../docs/design/auth.md#91a-scriptsbootstrap_adminpy--prod-d5)). They'd have to redeem within the 24 hours, like everyone else.
- **Race with a live token.** Deleting a Cognito user doesn't invalidate an ID token it already holds, which lasts up to 60 minutes ([`auth.md` §7](../docs/design/auth.md#7-token-lifetime-and-refresh)). A redemption in that window would create a `User` row for a `sub` Cognito no longer has. To prevent it, the sweep first writes a tombstone at `COGNITO_SUB#{sub}`, with a TTL a little over the token lifetime, and only then deletes the user:
  - `/invites/redeem` step 4 treats a tombstone as `401`;
  - a redemption that read before the tombstone landed fails step 6's existing `attribute_not_exists(pk)` condition.
- **UX.** Home's no-group state would add "Accounts that don't join a group within 24 hours are removed. You can sign in again any time with an invite." Signing in again creates a fresh account, and nothing is lost, because nothing was stored.
- **Scale.** `ListUsers` returns 60 users a page and is rate-limited, which is fine for a pool of hundreds or a few thousand. A much larger pool would need sign-ups recorded as they happen, instead of a full sweep.
- **Ops.** Count deletions in a metric, and let the account error alarm cover failures.

**Open questions.**
- Ship §12.3 alone, or both? §12.3 needs no change to how invites work. §12.2 is the only way to actually stop identities from being created.
- Under §12.2, should newcomers be Google-only, or should D5's rule for bound invites be relaxed for Facebook?
- Is 24 hours long enough for someone who signs in on one device and opens the invite link on another, a day later?

---

## 13. Self-serve group creation, with site-admin approval

Today a `Group` is created only by `scripts/bootstrap_admin.py`, out-of-band ([`auth.md` §9.1](../docs/design/auth.md#91-scriptsbootstrap_adminpy--dev)/§9.1a) — there's no API route a signed-in member can call to start a new group. This adds one, gated behind approval by a new, site-wide role.

### 13.1 Requesting a group

- The entry that ends the header's group switcher menu ([`frontend.md` §4.1](../docs/design/frontend.md#41-shell)) and the one under Settings → Your groups, both **Join with an invite code** today, become **＋ Join or Create a New Group**. Each opens a new page that offers both: paste an invite code (today's `JoinForm`), or request a new group (the form below).
- The form asks for a group name and a short description. The submitter becomes that group's admin once (and if) it's approved.
- `POST /groups/requests` (new route, any authenticated user) creates a `GroupRequest` row: `pk=GROUPREQ#{request_id}`, holding `name`, `description`, `requested_by`, `status` (`pending` | `approved` | `rejected`), `created_at` and `decided_at`/`decided_by`. It does **not** create a `Group` row yet — nothing exists for other members to see or join until a site admin approves it.
- The requester sees their pending request's status on that page in place of the request form, so they can't submit a second one while the first is undecided.

### 13.2 The Site Admin role

This is new: every role that exists today ([`entities.rs`](../backend/crates/domain/src/entities.rs) `enum Role`) is scoped to one group. Approving group requests needs a role that isn't.

- **A `SiteAdmin` row**, not a field on `User`: `pk=SITEADMIN#{user_id}`, so granting or revoking one is a single conditioned Put/Delete rather than a migration, and checking "is this caller a site admin" is a single `GetItem` any handler can make.
- **The bootstrap admin is a site admin from the start.** `scripts/bootstrap_admin.py` writes the `SiteAdmin` row for the account it creates (both the dev and prod paths, [`auth.md` §9.1](../docs/design/auth.md#91-scriptsbootstrap_adminpy--dev)/§9.1a), so there's always at least one.
- **A site admin can grant the role to others.** `PUT /site-admins/{userId}` and `DELETE /site-admins/{userId}`, both site-admin-only, let the role spread past the bootstrap account without another script run. A site admin can't remove themselves if they're the last one, the same kind of guard admin-removal already has at the group level ([`api.md`](../docs/design/api.md), group admin demotion rules).
- **Scope stays narrow in v1.** A site admin's only power is deciding group requests (§13.3) — not reading groups' content, not moderating members. Broader site-admin powers are a separate decision if they're ever needed.

### 13.3 Deciding a request

- A new **Site admin** surface (`/site-admin`, reachable only to site admins — anyone else gets the usual not-authorized screen) lists pending `GroupRequest` rows with the name, description and requester.
- **Approve** (`POST /groups/requests/{requestId}/approve`): one transaction that flips the request to `approved` and creates the `Group` row plus the requester's `GroupMembership` as `admin` — the same shape `bootstrap_admin.py` writes by hand today, so nothing about group creation changes once this lands, only who can trigger it. The requester gets a push: "Your group '{name}' was approved — you're the admin."
- **Reject** (`POST /groups/requests/{requestId}/reject`, optional reason): flips the request to `rejected`. Nothing was ever created, so there's nothing to delete — matching the "approved request creates the group, rejected request creates nothing" shape above rather than creating-then-deleting a group. The requester gets a push with the reason, if one was given.
- Decided requests drop off the pending list but aren't deleted, so there's a record of what was asked for and who decided it.

### 13.4 Open questions

- Should a rejected requester be able to resubmit immediately, or is there a cooldown?
- Does a new group need any default `CycleSettings` beyond what `bootstrap_admin.py` already picks, or a way for the requester to set them (cadence, timezone) at request time rather than after approval?
- Should site admins be notified (push or email) when a request comes in, rather than having to check `/site-admin`?
- Is a `SiteAdmin` row the right shape, or should this ride on a Cognito group/custom attribute instead, given Cognito already issues the JWT every request carries?

---

## 14. Instagram Reels embedded in answers and comments

A member pastes an ordinary Instagram Reel link into an answer or a comment, and readers see the Reel playing inline, the way Discord, Slack and X turn a pasted link into an embed. Members never paste embed HTML: a raw `<script>` or `<iframe>` from a user is an XSS hole, and the sanitizer already strips both ([`engagement.md` §5](../docs/design/engagement.md#5-sanitization)).

### 14.1 UX

- **Paste and detect.** The member copies a Reel link from the Instagram app or a browser and pastes it into the response editor or the comment composer. Nothing else is needed.
- **Live preview.** As soon as the field holds a valid Reel URL:
  - a light loading skeleton shows under the text box
  - then a preview of the embed, with a small **×** (Remove embed) so the member can post it as a plain link instead
- **Display.**
  - **In answers**, the full vertical Reel player, capped at about 400–540 px wide so it doesn't dominate a desktop screen.
  - **In comments**, a compact card (thumbnail and a **Watch Reel** button) that keeps threads scannable, expanding to the full player only when tapped.
- **Fallback.** A Reel from a private account, or with embedding turned off, renders as a clean link card rather than Instagram's broken-embed box.
- **No layout shift.** The container reserves its size before the embed loads (`aspect-ratio: 9 / 16`, or a ~500 px minimum height), so the edition doesn't jump while a member is scrolling.

### 14.2 Architecture

| Layer | Approach |
|---|---|
| URL extraction | A strict regex for `instagram.com/reel/{shortcode}` (and `/reels/`, `/p/` if wanted), applied in both the frontend and the backend. Anything else stays an ordinary link. |
| Resolution | The backend passes the clean URL to Meta's Instagram oEmbed endpoint (`GET https://graph.facebook.com/{version}/instagram_oembed?url=…`) with a server-side app access token. The token can't ship in the bundle, so unlike GIPHY ([`frontend.md` §18.3](../docs/design/frontend.md#183-giphy-picker-and-renderer)) this needs a Lambda. |
| Caching | The oEmbed response (embed HTML, thumbnail URL, author name) is cached in DynamoDB, so page loads don't hit Meta's rate limits. Check Meta's platform terms on how long it may be kept, and which fields the response still carries. |
| Rendering | The embed renders inside a sandboxed `<iframe>`, or Instagram's `embed.js` inside an isolated component. User HTML is never injected into the app's DOM. |

**Storage.** Like a GIF ([`frontend.md` §18.3](../docs/design/frontend.md#183-giphy-picker-and-renderer), *Storage*), the Reel can live in the body as text, here simply the link itself. No new attribute is needed, and an older client renders it as a plain link, so the renderer can ship before the paste detection.

### 14.3 Things to know before building it

- **Meta App Review.** The official oEmbed API needs a registered Meta developer app with the oEmbed Read feature approved. The Facebook IdP already has a Meta app ([`decisions.md`](../docs/decisions.md)), which may be reusable for this.
- **SPA re-rendering.** `embed.js` scans the page once on load. In React, `window.instgrm.Embeds.process()` has to be called from an effect whenever new answers or comments mount.
- **Fits the existing rules?**
  - The sanitizer's forbidden list includes `iframe` and `embed` ([`engagement.md` §5](../docs/design/engagement.md#5-sanitization)). The iframe must come from our own component, never from the body.
  - The CSP gains `frame-src https://www.instagram.com`, plus `script-src` for `embed.js` if it's used ([`frontend.md` §12.1](../docs/design/frontend.md#121-content-security-policy)).
  - **Privacy is the same trade-off as GIFs ([`frontend.md` §18.6](../docs/design/frontend.md#186-privacy)), only bigger.** Every reader's browser contacts Instagram, where most members are logged in, so Meta learns who read which edition. GIFs were decided on for every group with no setting ([D13](../docs/decisions.md#d13)), but Reels need their own owner decision: perhaps a per-group setting, off by default, and maybe tap-to-load for readers.
- **Demo mode** must make no Instagram calls, so the mock renders a local placeholder card ([`frontend.md` §17](../docs/design/frontend.md#17-demo-mode)).

### 14.4 Open questions

- Reels only, or any Instagram post (`/p/`)? Other platforms (TikTok, YouTube Shorts) through the same pattern?
- oEmbed through a Lambda, or the token-free `https://www.instagram.com/reel/{shortcode}/embed` iframe URL, which needs no Meta app but has no preview data and no supported contract?
- The privacy decision, recorded in [`decisions.md`](../docs/decisions.md).
