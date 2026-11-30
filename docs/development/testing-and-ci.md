# Testing & CI/CD

For anyone writing tests or opening a PR: what gets tested, how, and what runs in CI. This page is the source of truth for **what gets tested**; [`environments.md`](environments.md) is the source of truth for the **developer experience** of running those tests day to day — per-machine commands for running the suites locally are there (§10) and in `CLAUDE.md`. When this page and the actual CI workflow files disagree, [`.github/workflows/`](../../.github/workflows/) wins.

---

## 1. Test pyramid by component

- **E2E (Playwright):** a small set of golden-path flows (§4.3).
- **Integration (Rust + DynamoDB Local):** every access pattern, every transaction, the lifecycle and image-pipeline suites.
- **Unit (Rust + Vitest):** pure functions and components; the bulk of the tests.

---

## 2. Rust backend tests

### 2.1 Unit (in-crate)

No IO; run on every `cargo test`. Mandatory surfaces:
- `persistence/keys.rs`: every key builder (gold-master strings).
- Env-derived behaviour in library crates (e.g. `shared::http::error_type_uri_from`). Each Lambda's `main.rs` env reads are entry glue ([`coding-standards.md` §2.3](coding-standards.md#23-error-handling)).
- Every pure validation function: emoji predicate, image MIME check, push-endpoint host allowlist, field validators. Markdown sanitising is frontend-only (Vitest).

There is no JWT verifier to test: API Gateway's Cognito authorizer verifies tokens before a Lambda runs ([`auth.md` §6](../design/auth.md#6-jwt-verification-on-the-backend)).

### 2.2 Integration

Integration tests live per crate under `crates/<crate>/tests/`, run against a shared DynamoDB Local, and build their repo with `persistence`'s `test-utils` feature (`make_test_repo()`, which creates a table for the test and deletes it when the test ends). Use unique group IDs per test: the membership cache is process-wide.

- **Access patterns:** ≥1 test per pattern AP1–AP24 ([`data-model.md` §3](../design/data-model.md#3-access-patterns--index-map)).
- **Transactions:** ≥1 test per transaction ([`data-model.md` §4](../design/data-model.md#4-transactional-invariants)). The high-stakes ones (vote, publish-response, redeem-invite) also have `tokio::join!` concurrency tests.
- **Lifecycle suite:** the list in [`lifecycle.md` §11](../design/lifecycle.md#11-tests).
- **Image pipeline and deletion:** the list in [`media.md` §10](../design/media.md#10-tests), run against `lambda-image-process` and `media-delete` directly.
- **Engagement:** the list in [`engagement.md` §8](../design/engagement.md#8-tests).

### 2.3 Contract test

`backend/crates/domain/tests/openapi_contract.rs` loads `shared/openapi.yaml` and round-trips every example payload through its `domain::api` type via an explicit `ROUTE_TABLE` of `(method, path, "request"|status) → type`. A YAML example without a table row fails, and so does a row without an example. It also checks that the `GradientSlug`/`AvatarColorSlug`/`FieldErrorCode` enums match `shared::config` and `domain`. Runs under `cargo test -p domain`, with no Docker.

A new or changed route needs a YAML example per request and response body and a `ROUTE_TABLE` row in the same PR. A missing example is a missing test.

### 2.4 Running locally

There is no `integration` feature flag: plain `cargo test --workspace` runs unit, contract and DynamoDB Local tests. It needs DynamoDB Local running: `make dynamodb-local` from the repo root ([`environments.md` §10.1](environments.md#101-docker-and-dynamodb-local-by-platform) has the per-machine commands).

```bash
cd backend
cargo fmt --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace                            # unit + contract + DynamoDB Local
cargo test -p domain                              # contract test only, no DynamoDB Local
cargo test -p lambda-questions --test lifecycle   # one suite
```

Every test binary shares the one DynamoDB Local, so tests run at default parallelism without starting any containers. `make_test_repo` checks the server answers (and panics with the fix if it doesn't), and sets SDK timeouts so a stuck request fails instead of hanging. CI runs the same `cargo test` with DynamoDB Local as a `services:` container (§6.2).

---

## 3. CDK tests

`infra/tests/` uses `aws_cdk.assertions`; run with `pytest infra/tests/`. Assert:
- Each handler by `FunctionName` rather than total Lambda counts (CDK adds its own helper functions). `PreSignUp` lives in `AuthStack`, the tick Lambdas in `NotificationsStack`, `lambda-image-process` in `MediaPipelineStack`.
- Cognito has two app clients in `dev` (`frontend` + `admin-bootstrap`) and one in `prod`.
- Each Lambda role's IAM policy matches the documented least-privilege scope ([`infrastructure.md` §10](../design/infrastructure.md#10-iam-least-privilege-summary)).
- Every API route has the JWT authorizer: there are zero public routes.
- DynamoDB keys, TTL attribute and both GSIs; S3 Block Public Access fully on for all three media buckets ([`decisions.md`](../decisions.md#presigned-s3-media)).
- Each media-signing Lambda's `s3:GetObject` grant is scoped to the right prefix (`img/*`, `avatar/*`, or both) on the processed bucket, never the whole bucket ([`infrastructure.md` §6.2](../design/infrastructure.md#62-lambda-functions-request-handlers)).

---

## 4. Frontend tests

### 4.1 Vitest

Component and unit tests with React Testing Library, including:
- the `ResponseEditor` save loop: debounce, flush on blur/hidden, retry on failure (last-write-wins, no conflict UI; [`api.md` §7.3](../design/api.md#73-put-groupsgroupidnewsletterscycleidquestionsquestionidmy-response))
- `PollWidget` state transitions and `ReactionBar` toggles
- the markdown sanitiser (strip script, allow headings, allow `image:` tokens)
- `utils/dates.ts` against fixed clocks in several group timezones

### 4.2 API mocking for component tests

Component tests `vi.mock` `api/client` and seed the TanStack Query cache, with fixtures typed against `types/api.ts` so contract drift fails `tsc`. Not MSW: `api/mockTransport.ts` (the stateful in-memory API behind `npm run dev`) already exists, and `api/client.test.ts` covers fetch-level behaviour by stubbing `fetch`. There is no shared factory module; fixtures are inline.

### 4.3 Playwright E2E

Three projects:
- **`mock`** (default, no env needed): `vite build --mode e2e` (checked-in `.env.e2e`, mocks on) served with `vite preview`. Runs the CSP checks from [`frontend.md` §12.1](../design/frontend.md#121-content-security-policy) against a real production build, plus the golden paths the mock transport supports (it has no auth and no dev tick routes). The viewport is phone-sized (390×844), since the app is a mobile-first PWA.
- **`demo`** (also by default): the same `.env.e2e` with `VITE_USE_MOCKS=false`, built into `dist-e2e-demo` and served on :4174, the shape of a deployed build. Covers the `/demo` mode of [`frontend.md` §17](../design/frontend.md#17-demo-mode): entering from Home and by deep link, exiting, a signed-in visitor's session left alone, a sign-in in another tab ending the demo, and a session (including an image upload) that sends nothing off the site except web-font requests and leaves browser storage unchanged.
- **`dev`**: runs only when `E2E_BASE_URL` is set, against a deployed stack, with a real Cognito user (`E2E_USERNAME`/`E2E_PASSWORD`). Its tests are still scaffolded as `fixme`; the dev stack they need is now deployed. `make seed` gives the bootstrap admin a new random password on every run, so the E2E user must be a separate Cognito user, or the seed must pass a fixed `--admin-password` from the same secret.

Golden paths (≤10):
1. Sign in → no groups → redeem invite → see group.
2. Suggest a candidate question → see it in the list.
3. Upvote a candidate → count increments.
4. Cycle opens (via `POST /admin/dev/tick/cycle`) → see questions.
5. Save draft → close tab → reopen → draft persists.
6. Upload an image → `ready` → renders in preview.
7. Publish answer → cycle closes → comments enabled.
8. Comment on an answer → see it on reload.
9. React with emoji → toggle off → toggle on a different emoji.
10. Upload avatar → ready → `PATCH /me` → avatar in the member list.

Time fast-forwarding uses the dev-only tick routes ([`api.md` §11a](../design/api.md#11a-dev-only-endpoints)), which return 404 outside dev.

---

## 5. Lint, format, type-check

### 5.1 Rust

`cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo deny check` (licences, advisories, crates.io-only sources; each ignore in `backend/deny.toml` carries a reason).

### 5.2 Frontend

`eslint .`, `prettier --check .`, `npm run typecheck` (`tsc --noEmit` for the app and the service worker). No stylelint: the only stylesheet holds the Tailwind directives.

### 5.3 Python (CDK)

`ruff check`, `ruff format --check`, `mypy --strict`, `cdk synth` for dev and prod. `scripts/` gets the same ruff and `mypy --strict` checks, and its unit tests (`pytest scripts/tests`) run alongside `infra/tests`.

---

## 6. GitHub Actions workflows

Seven workflows, each with a header comment explaining it. Every `uses:` is pinned to a full commit SHA with a `# vX.Y.Z` comment, and `.github/dependabot.yml` bumps them in one weekly PR. Node comes from `.nvmrc` everywhere. Deploy-shaped steps stay off until repo variables enable them, so `main` is green without AWS. The variable and secret list is in [`.github/workflows/README.md`](../../.github/workflows/README.md).

OIDC roles live in `CiStack` (`infra/opennewsletter/ci_stack.py`):
- **`GithubDeployRole`** trusts `ref:refs/heads/main` (the dev deploy) and `environment:production` (the prod deploy), and may only assume the CDK bootstrap roles.
- **`GithubDiffRole`** trusts pull requests and assumes **no** bootstrap role: the PR job runs the branch's own code, and the bootstrap lookup role's `ReadOnlyAccess` could scan the table and read private media. It gets only `DescribeStacks`/`GetTemplate` on the dev and prod stacks and `CiStack`, and `cdk diff` runs with `--no-change-set`.

### 6.1 `frontend-ci.yml`

PRs and pushes to `main` touching `frontend/**` or shared types: `npm ci`, typecheck, ESLint, Prettier, `npm run test:coverage` (artifact uploaded), `npm run build`.

### 6.2 `backend-ci.yml`

PRs and pushes touching `backend/**`: fmt, clippy, `cargo deny`, `cargo test --workspace` (against a DynamoDB Local `services:` container, image `amazon/dynamodb-local:2.0.0`), `cargo lambda build --release --arm64`.

### 6.3 `infra-ci.yml`

PRs and pushes touching `infra/**` or `scripts/**`: ruff, mypy and pytest over both `infra/` and `scripts/`, then `cdk synth` dev + prod. It installs `scripts/requirements.txt` as well as `infra/requirements.txt`, because mypy needs boto3 and py-vapid installed to check the scripts. On PRs, when `vars.AWS_DIFF_ROLE_ARN` is set, `cdk diff --context env=dev --no-change-set` is posted as a comment, using the same `DEV_` config variables as the dev deploy. Release PRs (base `release`) skip it and get a prod diff from `release-preview.yml` instead (§6.4). `scripts/cdk_diff_comment.sh` runs both diffs and puts the output in a collapsed code block.

### 6.4 `deploy.yml`, `release-preview.yml` and `release.yml` — dev auto-deploy, prod on a release PR

`deploy.yml` deploys dev on every push to `main`. `release.yml` deploys prod on every push to the `release` branch. The manual gate is a release PR from `main` into `release`, merged by the owner with a **merge commit** (not squash or rebase). A direct `git push origin main:release` also works: the first release creates the branch this way, and it's the break-glass path. The tip of `release` is what's in prod.

**Release PR** (`release-preview.yml`, on PRs into `release`, all paths):
1. Refuse a head that isn't this repo's `main`.
2. When `vars.AWS_DIFF_ROLE_ARN` is set, post `cdk diff --context env=prod --no-change-set` as a sticky comment, using the prod config variables. It re-runs as `main` moves, since the PR follows `main`.
3. Fail unless `deploy.yml`'s dev deploy of the head commit succeeded, or warn while it's still running. Both workflows run only when `vars.DEPLOY_ENABLED == 'true'`.

**Config.** Unprefixed repo variables (`ROOT_DOMAIN`, `APP_SECRET_ARN`, `BOOTSTRAP_ADMIN_EMAIL`, …) are prod's; the dev job maps `DEV_*` variables onto the same names, so dev can never pick up a prod value. `ALARM_EMAIL` is shared (`CiStack` is account-wide). Each job fails fast on an empty app-secret ARN.

**Who can release.** A job with `environment: production` gets the OIDC subject `repo:…:environment:production`, which carries no branch, so the `production` environment **must** restrict deployment branches to `release`. Repo rulesets let only the owner create or update `release`, and block force pushes and deletion for everyone, so it only moves forward. Setup: [`.github/workflows/README.md`](../../.github/workflows/README.md#the-release-branch-and-the-production-environment).

**Dev job** (`deploy.yml`):
1. Build every Lambda (`cargo lambda build --release --arm64`), check none is a stub (`scripts/check_lambda_binaries.sh`), and upload them as a tarred artifact (keeps the exec bit), kept 30 days. The build takes ~7 minutes even with a warm Rust cache, so the binaries are also cached under a hash of `backend/**` and `rust-toolchain.toml`: a push that doesn't change those restores them and skips the build. The artifact is uploaded either way.
2. Assume `GithubDeployRole` via OIDC; `cdk deploy --context env=dev --all --require-approval never --concurrency 4 --outputs-file cdk.out/dev-outputs.json`. `--all` includes the account-wide `CiStack`; `--concurrency` deploys stacks that don't depend on each other side by side.
3. `scripts/write_frontend_env.py --env dev --strict` writes `frontend/.env.dev` from those outputs, failing on any empty value. `npm run build -- --mode dev`, with `VITE_REDIRECT_URI` set to `https://$DEV_ROOT_DOMAIN/auth/callback`; add `CNAME` (`DEV_ROOT_DOMAIN`) and `404.html`; push `dist/` to this repo's `gh-pages`, which GitHub Pages serves as the dev site.

**Prod job** (`release.yml`; `environment: production`):
1. Resolve the `main` commit being released. A pushed `main` commit is used as is. A release PR's merge commit resolves to its second parent, which must be on `main` and have the identical tree. Anything else, such as a squash merge, is refused. Then find `deploy.yml`'s run for that commit, wait for its dev job if it's still running, and refuse unless it succeeded. Prod only gets what dev ran first.
2. Check the prod variables, `PROD_PAGES_REPO` and the `PROD_PAGES_DEPLOY_KEY` secret, before deploying anything.
3. Download that dev run's Lambda artifact, so prod runs exactly what ran in dev. A commit whose artifact has expired (30 days) can't be released.
4. `cdk deploy --context env=prod '*-prod' --require-approval never --concurrency 4`: every prod stack, but not `CiStack`, which only the dev job deploys.
5. `npm run build` with the prod `VITE_*` env, add `CNAME`, copy `index.html` → `404.html` ([`frontend.md` §14.5](../design/frontend.md#145-github-pages-spa-fallback)), push `dist/` to the `gh-pages` branch of `PROD_PAGES_REPO` with the `PROD_PAGES_DEPLOY_KEY` deploy key. A repo hosts only one Pages site and this repo's is dev, so prod's lives in its own repo.

**Concurrency.** Each workflow has its own group (`deploy-dev`, `deploy-prod`) that queues rather than cancels, so a deploy is never stopped mid-update and a dev deploy never waits on prod. The two can run side by side because they deploy disjoint stacks.

**Rolling back.** `release` can't be rewound. Revert the change on `main`, let dev deploy it, then open and merge a release PR again.

Backend and frontend always deploy together from one SHA, backend first. That makes the **expand → contract** rule ([`coding-standards.md` §8](coding-standards.md#8-pre-flight-checklist-for-any-code-writing-task)) load-bearing: an installed PWA runs its previous frontend until its service worker updates, so a route or field is removed only after the frontend that stopped using it has shipped. The SW activates new versions promptly (`activatePromptly`: `skipWaiting` + `clients.claim()`, not `autoUpdate`, which reloads open pages; [`frontend.md` §5.2](../design/frontend.md#52-service-worker--caching-strategy)).

### 6.5 `e2e.yml`

Nightly at 07:00 UTC and on manual dispatch: install Chromium, `npm run e2e`, upload traces on failure. Runs the `mock` and `demo` projects, and also the `dev` project when `vars.E2E_BASE_URL` is set. Per-PR stacks are a future idea (issue [#36](https://github.com/bquinn17/OpenNewsletter/issues/36)).

---

## 7. Pre-commit hooks

Optional and not set up. A `.pre-commit-config.yaml` would run fmt, a fast clippy subset, ESLint/Prettier and ruff on staged files.

---

## 8. Coverage targets

Not enforced in CI, and only partly measured. `frontend-ci.yml` runs `npm run test:coverage` (`vitest run --coverage`) and uploads the report as the `frontend-coverage` artifact, but neither that workflow nor `vite.config.ts` sets a threshold — nothing fails the build on a drop, so the artifact only helps if someone opens it. `backend-ci.yml` has no coverage step at all (no `cargo tarpaulin`/`cargo llvm-cov`), so Rust coverage isn't measured anywhere in CI today. The table below is therefore a set of targets to aim for, not a report of current numbers:

| Component | Statement coverage target |
|---|---|
| `domain/`, `persistence/keys.rs` | ≥90% |
| Other backend crates | ≥75% |
| `frontend/src/utils/`, `state/` | ≥85% |
| Frontend components | ≥60% (E2E covers integration) |

---

## 9. Test data factories

`backend/crates/persistence/src/test_factories.rs` (gated `#[cfg(any(test, feature = "test-utils"))]`): builders for every entity with sensible defaults, plus `make_test_repo()`. The frontend has none (§4.2).

---

## 10. Fixtures

`lambda-image-process` tests build their sample images (JPEG, PNG, WebP, animated GIF, oversized, corrupt) in code. Media-URL signing (`media-urls`) needs no fixture key — it presigns with whatever AWS credentials the test/DynamoDB-Local harness already has, the same as any other S3 call. Frontend sample data lives in the `api/mock*.ts` routes and in each test file.

---

## 11. Observability validation

Not built. The idea: a nightly step asserting every Lambda logs a structured line per invocation and that the EMF namespace is populated after a smoke run. For now [`smoke-test.md`](../operations/smoke-test.md) checks the push EMF metrics by hand.

---

## 12. Schema migration handling

Adding an entity or GSI key:
1. Update [`data-model.md`](../design/data-model.md) and `keys.rs`.
2. For a new GSI, deploy CDK first (DynamoDB backfills it), then the code that uses it.

Never change an existing key shape in place: add a new attribute or key, dual-write, migrate (`scripts/migrate_<name>.py`), then remove the old one.

---

## 13. Manual smoke runbook

[`docs/operations/smoke-test.md`](../operations/smoke-test.md), parameterised by `ENV=dev|prod`. Run it on dev before merging the release PR, and on prod after the release deploys. Prod has no dev tick routes, so commenting and reacting can only be smoke-tested there on an edition that is already published.
