# Operator setup

One-time, out-of-band setup for each environment (`dev`, then `prod`): the domain, the Cognito hosted-UI prefix, the Google and Facebook OAuth apps, VAPID keys for Web Push, the frontend's media origins, and the combined `opennewsletter/{env}` Secrets Manager secret the credentials land in, plus the alarm contact email and, for prod, the bootstrap admin's email. None of this is in CDK — a human does it once per environment before that environment's first deploy. [`auth.md` §10](../design/auth.md#10-identity-provider-setup-design-relevant-facts) summarizes why each piece exists; [`runbook.md`](runbook.md) is what you run afterward.

Values are recorded in `.env.local`, a plain `KEY=value` file you create yourself at the repo root (gitignored). [`infra/opennewsletter/config.py`](../../infra/opennewsletter/config.py)'s `load_config` reads it — via `python-dotenv` if installed, otherwise a small built-in parser — then falls back to real environment variables for any key it doesn't find, so the same keys work locally or in CI. `scripts/bootstrap_admin.py` reads the same config in prod mode. Each step below names the keys to add.

**Caution.** `load_config` reads `.env.local` the same way for `prod` as for `dev` — the file has no per-environment split — so a stray dev value (`APP_SECRET_ARN` especially) can leak into a local `prod` `cdk synth` or `cdk deploy`. Either keep `.env.local` dev-only and pass prod values as real environment variables for any local prod command, or double-check its contents first. CI has no `.env.local`, so this only affects local operator runs (tracked in [#54](https://github.com/bquinn17/OpenNewsletter/issues/54)).

---

## 1. Decide on a domain

Pick a real domain (e.g. `opennewsletter.example.com`). Two subdomains will be used:

- root → frontend (GitHub Pages)
- `api.` → API Gateway

Images are served straight from a private S3 bucket by presigned URL ([`decisions.md`](../decisions.md#presigned-s3-media)), so they need no subdomain.

Create a Route53 hosted zone (or your DNS provider's equivalent) and record the hosted zone ID — or skip Route53 entirely and manage DNS at your registrar instead (saves the $0.50/mo hosted-zone charge); leave `HOSTED_ZONE_ID`/`HOSTED_ZONE_NAME` unset in that case and add the ACM validation CNAMEs manually when `cdk deploy` prints them.

**`.env.local`**: `ROOT_DOMAIN`, `API_DOMAIN`, `HOSTED_ZONE_ID`.

---

## 2. Decide on a Cognito hosted-UI domain prefix

Something like `opennewsletter-dev`. The OAuth redirect URI both IdPs will use is:

```
https://{prefix}.auth.us-east-1.amazoncognito.com/oauth2/idpresponse
```

You can register the IdPs with a placeholder prefix now and update it after the user pool deploys, or wait until then. Either works.

---

## 3. Google OAuth client

Google Cloud Console → APIs & Services → Credentials → Create OAuth 2.0 Client ID (Web).

- Authorized redirect URI: the Cognito URI above.
- Authorized JS origin: `https://opennewsletter.example.com`.
- Record the client ID and secret — they go into the combined secret in step 7, not a dedicated Secrets Manager secret ([D7](../decisions.md#d7)).

(No Apple Sign In step. Google and Facebook only — Apple Developer membership is $99/yr, which the owner declined.)

---

## 4. Facebook Login

Meta for Developers → Create App → Add Facebook Login product.

- Valid OAuth Redirect URI: Cognito URI above.
- Record the app ID and secret for step 7 ([D7](../decisions.md#d7)).

---

## 5. VAPID keys for Web Push

```sh
source infra/.venv/bin/activate   # py-vapid comes from scripts/requirements.txt
python scripts/generate_vapid_keys.py --subject mailto:you@example.com --out vapid.json
```

Keep `vapid.json` around for step 7 — its keys fold into the combined secret rather than a dedicated `opennewsletter/vapid/dev` secret ([D7](../decisions.md#d7)) — then delete it.

---

## 6. Frontend media origins

The prod frontend build bakes two media values into its Content-Security-Policy ([`frontend.md` §12.1](../design/frontend.md#121-content-security-policy)): the processed bucket's origin, which serves every image and avatar, and the two originals buckets' origins, which take the upload `PUT`s. Bucket names are deterministic ([`infrastructure.md` §5.1](../design/infrastructure.md#51-s3-buckets-mediapersistentstack)), so the values follow from the AWS account ID:

```sh
VITE_MEDIA_BASE_URL=https://opennewsletter-media-processed-prod-{accountId}.s3.us-east-1.amazonaws.com
VITE_UPLOAD_ORIGINS="https://opennewsletter-media-originals-prod-{accountId}.s3.us-east-1.amazonaws.com https://opennewsletter-avatars-originals-prod-{accountId}.s3.us-east-1.amazonaws.com"
```

Store them as the GitHub secrets `VITE_MEDIA_BASE_URL` and `VITE_UPLOAD_ORIGINS`, next to the other prod `VITE_*` build values; `deploy.yml`'s prod build reads them (see [`.github/workflows/README.md`](../../.github/workflows/README.md)). After the first prod deploy of `MediaPersistentStack`, check them against its `MediaBaseUrl` and `UploadOrigins` outputs ([`infrastructure.md` §5.4](../design/infrastructure.md#54-outputs)): the CSP must match the presigned URL host exactly. Dev needs nothing here, because `scripts/write_frontend_env.py` writes both values into `frontend/.env.dev` from those outputs.

---

## 7. Combine credentials into one Secrets Manager secret per env

The credentials from steps 3–5 all land as keys inside **one** JSON secret per environment, `opennewsletter/{env}` ([D7](../decisions.md#d7)):

```json
{
  "google_client_id": "...",
  "google_client_secret": "...",
  "facebook_app_id": "...",
  "facebook_app_secret": "...",
  "vapid_public_key": "...",
  "vapid_private_key": "...",
  "vapid_subject": "mailto:you@example.com"
}
```

Build it with `jq` from the pieces collected above (adjust field names to match `vapid.json`'s actual shape) and create the secret:

```sh
jq -n \
  --arg google_client_id "$GOOGLE_CLIENT_ID" \
  --arg google_client_secret "$GOOGLE_CLIENT_SECRET" \
  --arg facebook_app_id "$FACEBOOK_APP_ID" \
  --arg facebook_app_secret "$FACEBOOK_APP_SECRET" \
  --arg vapid_public_key "$(jq -r .publicKey vapid.json)" \
  --arg vapid_private_key "$(jq -r .privateKey vapid.json)" \
  --arg vapid_subject "mailto:you@example.com" \
  '{google_client_id:$google_client_id, google_client_secret:$google_client_secret,
    facebook_app_id:$facebook_app_id, facebook_app_secret:$facebook_app_secret,
    vapid_public_key:$vapid_public_key, vapid_private_key:$vapid_private_key,
    vapid_subject:$vapid_subject}' \
  > opennewsletter-dev-secret.json

aws secretsmanager create-secret --name opennewsletter/dev \
  --secret-string file://opennewsletter-dev-secret.json

rm opennewsletter-dev-secret.json vapid.json   # never commit either of these
```

**Migrating from three separate secrets.** If `opennewsletter/oauth/google/dev`, `opennewsletter/oauth/facebook/dev` and `opennewsletter/vapid/dev` already exist from an earlier setup, read them with `aws secretsmanager get-secret-value`, fold their values into the `jq` command above, create `opennewsletter/{env}`, update `infra/opennewsletter/config.py` and any CFN dynamic references to point at it (`{{resolve:secretsmanager:<arn>:SecretString:google_client_id}}` etc.), confirm the stack deploys clean against the new secret, then delete the three old secrets:

```sh
aws secretsmanager delete-secret --secret-id opennewsletter/oauth/google/dev
aws secretsmanager delete-secret --secret-id opennewsletter/oauth/facebook/dev
aws secretsmanager delete-secret --secret-id opennewsletter/vapid/dev
```

Repeat the same for `prod` (`opennewsletter/prod`) as part of the M14 production deploy ([#83](https://github.com/bquinn17/OpenNewsletter/issues/83)) — see [`runbook.md`](runbook.md) "Repeat the one-time setup for prod".

**`.env.local`**: `APP_SECRET_ARN` (previously three separate ARNs: `GOOGLE_OAUTH_SECRET_ARN`, `FACEBOOK_OAUTH_SECRET_ARN`, `VAPID_SECRET_ARN`).

---

## 8. Operator contact email

Used for AWS Budgets notifications (one account-wide $5/mo budget) and, in prod, CloudWatch alarm notifications (alarms are prod-only) — both per [D7](../decisions.md#d7).

**`.env.local`**: `ALARM_EMAIL`.

---

## 9. Prod bootstrap admin email

The email the prod bootstrap admin will sign in with via Google. Prod has no password auth — `scripts/bootstrap_admin.py --env prod` instead writes an admin invite bound to this email ([D5](../decisions.md#d5)); see [`runbook.md`](runbook.md) "Bootstrap the production admin". Not needed for dev, which keeps password bootstrap.

**`.env.local`**: `BOOTSTRAP_ADMIN_EMAIL`.

---

## 10. Prod frontend Pages repo

This repo's GitHub Pages site serves dev (`dev.betterloop.site`), and a repo hosts only one Pages site, so `release.yml` publishes prod's frontend to a second repo. Not needed for dev.

1. Create a public, empty repo for it. It holds only built files, which are public anyway. Ours is [`bquinn17/betterloop-site`](https://github.com/bquinn17/betterloop-site).
2. Generate a key pair: `ssh-keygen -t ed25519 -N "" -C "opennewsletter release" -f prod-pages-key`.
3. In the new repo, Settings → Deploy keys → Add: paste `prod-pages-key.pub` and tick **Allow write access**.
4. In this repo, set the `production` environment secret (or repo secret) `PROD_PAGES_DEPLOY_KEY` to the contents of `prod-pages-key`, and the repo variable `PROD_PAGES_REPO` to `owner/repo`. Then delete both key files.
5. After the first release has pushed `gh-pages` there, set that repo's Pages source to the `gh-pages` branch, and its custom domain to `FRONTEND_DOMAIN`. The apex needs GitHub's `A`/`AAAA` records at your DNS provider ([`infrastructure.md` §8](../design/infrastructure.md#8-frontendstack)).

**GitHub**: variable `PROD_PAGES_REPO`, secret `PROD_PAGES_DEPLOY_KEY`.

## 11. GIPHY API keys

GIFs ([D13](../decisions.md#d13), [`frontend.md` §18](../design/frontend.md#18-the--attach-menu-and-gifs-from-giphy)) need a GIPHY API key in the frontend build. Without one, the build still works: the GIF item is hidden and existing GIFs show as their titles.

1. At [developers.giphy.com](https://developers.giphy.com/dashboard/), create an app of type **API** and copy its beta key. Create one app per env, so dev testing can't use up prod's hourly allowance.
2. Set the repo variables `DEV_VITE_GIPHY_API_KEY` (dev) and `VITE_GIPHY_API_KEY` (prod). They're variables, not secrets: the key ships in the bundle, and GIPHY's keys are public by design.
3. For `make fe` against dev, put `VITE_GIPHY_API_KEY=<dev key>` in `frontend/.env.dev.local` (gitignored). `make fe` runs Vite with `--mode dev`, which reads `.env.dev.local` on top of `.env.dev`, and `scripts/write_frontend_env.py` never overwrites it. Don't use `frontend/.env.local`: Vite loads it in every mode, so it would also replace the placeholder keys in `.env.development` (mock mode) and `.env.e2e`.

Watch usage on GIPHY's dashboard. A beta key allows 100 calls an hour across everyone using the app ([`frontend.md` §18.4](../design/frontend.md#184-the-shared-rate-limit)).

**GitHub**: variables `DEV_VITE_GIPHY_API_KEY`, `VITE_GIPHY_API_KEY`.

---

## Done when

All ARNs/IDs above are recorded in `.env.local` (or, in CI, as real environment variables and repo variables) and read by `infra/opennewsletter/config.py`'s `load_config`. The §6 media origins are set as GitHub secrets, and §10's Pages repo exists with its deploy key set.
