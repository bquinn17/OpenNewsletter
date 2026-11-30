# CLAUDE.md — repo guidance for AI assistants

This file is loaded into every Claude Code conversation in this repo. Keep it short.

## Required reading before writing code

1. [`docs/overview.md`](docs/overview.md) — system map, glossary, repo layout
2. [`docs/development/coding-standards.md`](docs/development/coding-standards.md) — style, linting, testing, error handling, naming, comments, commits, PR conventions
3. For any UI work: [`docs/design/design-language.md`](docs/design/design-language.md) — what the app should feel like, the color, type and layout rules, the components to reuse, and a checklist for each screen

A milestone or task is not "done" until its work conforms to those standards. The pre-flight checklist at [`coding-standards.md` §8](docs/development/coding-standards.md#8-pre-flight-checklist-for-any-code-writing-task) applies before opening any PR.

The rest of the documentation is indexed in [`docs/README.md`](docs/README.md): one design page per subsystem under `docs/design/`, plus development and operations guides. Code comments cite design sections as `docs/design/<page>.md` §N, so **never renumber a doc's sections**; reword headings freely and add new sections at the end.

## Running the Rust tests (read this before `cargo test`)

The integration tests share one DynamoDB Local at `http://127.0.0.1:8000` (override with `DYNAMODB_LOCAL_ENDPOINT`); each test creates and deletes its own table in it. **Start it before `cargo test`** with `make dynamodb-local` from the repo root, which needs Docker. It keeps running until `make dynamodb-local-stop`. The repo is developed on two machines with different setups — **check `uname` to see which one you're on**. Agent shells are non-login and non-interactive, so they don't read shell profiles: **every** command must set `PATH`/`DOCKER_HOST` inline.

**macOS (Apple Silicon)** — Rust via rustup (`~/.cargo/bin`), Docker via Colima, Python 3.12 via Homebrew, Node 24 via nvm (pinned in `.nvmrc`):

```bash
export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:$PATH" && make dynamodb-local && cd backend && gtimeout 1800 cargo test --workspace 2>&1
```

macOS has no `timeout`; use `gtimeout` (Homebrew `coreutils`). If `docker info` fails, the Colima VM is stopped: `colima start`. Colima uses CPU while it runs, so stop it (`make dynamodb-local-stop && colima stop`) when you're done, if it wasn't running before.

**Windows (WSL2, Ubuntu 20.04)** — Docker runs rootless under WSL2, so the `docker` CLI needs `DOCKER_HOST`:

```bash
export DOCKER_HOST=unix:///mnt/wslg/runtime-dir/docker.sock && make dynamodb-local && cd backend && timeout 1800 cargo test --workspace 2>&1
```

Notes:
- Env vars do not persist between tool calls — repeat the `export` in each command, don't run it once on its own.
- Always wrap in `timeout`, so a hung run can't block forever.
- A `DynamoDB Local isn't answering at …` panic means the container isn't running (or Docker isn't), not that the tests are broken. `cargo test -p domain` and `cargo test --lib` need neither.

**Frontend checks** (from `frontend/`; no Docker needed; on macOS prefix the nvm loader below):

```bash
npm run typecheck && npx eslint . && npx prettier --check . && npm test && npm run build
```

**CDK synth** (from `infra/`; same command on both machines, but on macOS prefix the nvm loader below). The venv puts `infra/bin/cdk`, a wrapper for `npx aws-cdk@2`, on `PATH` as `cdk`:

```bash
source .venv/bin/activate && cdk synth --quiet
```

Under the hood that's exactly `npx aws-cdk@2`. Don't use `npx cdk` or a global `cdk` install. When npx runs a globally installed binary it puts that binary's directory first on `PATH`, and on macOS that's `/opt/homebrew/bin`, whose `python3` then shadows the venv's. Synth then fails with `No module named 'aws_cdk'` even though the venv is fine.

**macOS Node prefix.** Agent shells don't load nvm, so a bare `node` falls through to whatever else is on `PATH`. Load nvm explicitly; `nvm use` reads `.nvmrc`:

```bash
export PATH="/opt/homebrew/bin:$PATH" NVM_DIR="$HOME/.nvm" && source /opt/homebrew/opt/nvm/nvm.sh && nvm use >/dev/null &&
```

Full first-time setup for each machine: [`docs/development/environments.md`](docs/development/environments.md) (which also covers which test layers need Docker at all).

## What this app is

OpenNewsletter is a multi-tenant PWA where small groups collaboratively produce a newsletter: monthly in prod, weekly in dev (`CYCLE_FREQUENCY`, [`docs/design/lifecycle.md` §13](docs/design/lifecycle.md#13-cycle-cadence)). Members suggest and upvote candidate questions between cycles; at the start of each period (the 1st of the month, or the configured weekday and time) the top-voted questions promote into an active newsletter and a 7-day response window opens; at close, non-empty drafts auto-publish, the edition publishes, and comments/reactions become available.

## Architectural principles (must hold)

- **Idle backend.** Unauthenticated traffic never reaches Lambda. Static frontend on GitHub Pages; API Gateway only after Cognito issues a JWT.
- **Single repo, IaC-first.** Frontend, backend, infra, and ops scripts live here. CDK is source of truth for AWS resources.
- **Single-table DynamoDB.** All durable state lives in `OpenNewsletter` with two GSIs. Multi-tenancy is enforced via partition-key prefixes — see [`docs/design/data-model.md`](docs/design/data-model.md).
- **Strict tenant isolation.** Every group-scoped Lambda handler resolves caller memberships from the JWT and refuses any request whose group ID is not in that set. No exceptions.
- **Best-judgment defaults.** Numeric tunables (debounces, image dimensions, vote counts) live in `backend/crates/shared/src/config.rs` so they change in one place.

## Stack at a glance

Frontend: React 18 + TS + Vite + Tailwind, GitHub Pages.
Auth: Cognito User Pool, hosted UI, Google/Facebook IdPs. (Apple dropped — see [`docs/decisions.md`](docs/decisions.md#apple-idp-dropped); Apple Developer membership is $99/yr.)
API: API Gateway HTTP API + Cognito JWT authorizer → Rust Lambdas (`provided.al2023`, `cargo-lambda`).
Data: DynamoDB on-demand single table.
Media: private S3; API responses carry short-lived presigned GET URLs (see [`docs/decisions.md`](docs/decisions.md#presigned-s3-media)).
Notifications: Web Push (VAPID) directly from Lambda.
Scheduling: EventBridge (cycle tick + notify tick).
IaC: AWS CDK in Python.

## Glossary (use these terms exactly)

Group, Member, Cycle/Newsletter, Candidate question, Locked question, Response/Answer, Comment, Reaction, Invite, Push subscription, Leaderboard. Definitions in [`docs/overview.md` §5](docs/overview.md#5-glossary-use-these-terms-exactly).

## Picking up work

Work is tracked in [GitHub issues](https://github.com/bquinn17/OpenNewsletter/issues), not in repo files. **Start with the open issues** (`gh issue list`; filter with `--label`):
- the [`v1 release`](https://github.com/bquinn17/OpenNewsletter/milestone/1) GitHub milestone holds what the next release needs; its tracking issue lists the checks before, during and after it, with the blockers as sub-issues
- priority labels order the work: `P0` is needed for the release, `P1` comes alongside or soon after it, `P2` is later. Work P0 first; give every new issue a priority
- `blocker` blocks the next release; `dev gate` is a milestone gate still to check against dev; `operator task` is owner-only work (accounts, secrets, deploys, DNS); `owner question` needs the owner's call; `known gap` is a known shortfall in what's built; `future idea` is designed but not scheduled

Standing owner decisions (D1–D12 and later), with their reasoning, are in [`docs/decisions.md`](docs/decisions.md).

Git and the issues are the project's log. Closed `milestone` issues record what M0–M13.5 landed, the bugs found in review and the decisions taken; later work is recorded in its merged PR and the issue it closed. [`plans/archive/`](plans/archive/) holds archived plans (the original spec, the M0–M14 build order, past reviews); read them only for history.

When work finishes:
- the PR names the issue it closes (`Closes #N`) and records what landed, the bugs found in review and the decisions taken
- a new blocker, gap or follow-up found along the way becomes a new labelled issue, not a note in a file
- don't keep status, "what landed" or test counts in the repo

Standing rules learned the hard way:
- **API contract changes:** every new or changed route updates [`shared/openapi.yaml`](shared/openapi.yaml) and `ROUTE_TABLE` in `backend/crates/domain/tests/openapi_contract.rs` in the same change. Then re-run `scripts/codegen_types.sh` to regenerate `frontend/src/types/api.ts`. Changes are **expand → contract**: the backend must keep serving the previous frontend release (installed PWAs run old code until their service worker updates), so a field or route is removed only in a later release, after the frontend that stops using it has shipped.
- **Crate template:** new Lambda crates copy the layout of `lambda-questions` / `lambda-responses`: `lib.rs`, `router.rs`, `handlers.rs`, `state.rs`, `validation.rs`, and DynamoDB Local tests under `tests/`. The binary is named `<name>-api`. Wire it in `infra/opennewsletter/api_stack.py` and add a `FUNCTION_<binary>` entry to the `Makefile`.
- **Timestamps:** every instant is a `domain::Timestamp`, which writes RFC 3339 UTC with milliseconds (`2026-11-15T10:40:13.123Z`). A timestamp in a key attribute goes through `persistence::keys::key_timestamp`, which writes whole seconds ([`data-model.md` §1](docs/design/data-model.md#1-table-shape-recap)).
- **Test group IDs:** integration tests use unique group IDs, because the membership cache is process-wide.
- **PR screenshots:** upload them to the `pr-media` pre-release as `pr<N>-<name>` and embed the release download URL ([`coding-standards.md` §6.3](docs/development/coding-standards.md#63-prs)). Don't push them to a branch.
- **Spec gaps:** when you fill a gap in the spec, record the decision in the owning design page under `docs/` and in the PR description. Standing owner decisions also go in [`docs/decisions.md`](docs/decisions.md).

## Delegating to parallel agents

The owner prefers that work be delegated to cheaper sub-agents, running in parallel where possible, with the lead agent planning, reviewing and verifying. The pattern that has worked (M5, M6):

1. **Lead reads the spec first.** Read the milestone's doc sections and settle ambiguities *before* spawning agents. Write the decided semantics into the agent prompt verbatim, and put them into the docs yourself while the agents run.
2. **Split by directory so agents never edit the same files.** Typically:
   - a **backend agent** (Sonnet) covering `backend/`, `shared/openapi.yaml` and the generated `frontend/src/types/api.ts`
   - an **infra agent** (Haiku is enough) covering `infra/` and the `Makefile`
   - a **docs agent** if `docs/` needs sweeping

   Run them in the background, in parallel. Tell each one which paths it may *not* touch, and that others are working concurrently, so it doesn't "fix" their changes.
3. **Every agent prompt must include:**
   - **Search scope:** "Stay inside this repo directory (or below) for every search, grep, find, ls and read — never `$HOME` or `/`." An earlier agent searched far too widely.
   - **A template to mirror:** point at an existing crate or stack as the pattern.
   - **The platform-correct verify command:** copied from the section above, with env vars inline.
   - **A baseline:** have it run the relevant tests before changing anything, so it can compare against them afterwards.
   - **"Do not commit."**
   - **What to report back:** files changed, test results, spec contradictions hit, and anything unfinished.
4. **Lead verifies; don't take an agent's word for it.**
   - Read the diff of the risky core, such as a transaction or a state transition.
   - Re-run `cargo fmt --check`, clippy with `-D warnings`, the full workspace tests, `pytest infra/tests`, `ruff check`/`ruff format --check` and `cdk synth`, plus the frontend checks above when `frontend/` changed.
   - Then update the issues: the PR closes what's done, and follow-ups become new issues.

Commit only when the owner asks.

## When something is ambiguous

If a doc seems wrong or contradicts the code or another doc, **stop and surface it** rather than guessing. The docs are meant to be edited as we learn. For low-stakes gaps: pick the simplest default, document it in the owning page in the same PR, and continue.
