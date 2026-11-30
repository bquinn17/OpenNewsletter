#!/usr/bin/env bash
# Run a read-only `cdk diff` for one env and write it as a PR-comment body.
#
# Used by infra-ci.yml (PRs into main, against dev) and release-preview.yml
# (release PRs, against prod). The raw diff isn't markdown (`[+]`, box-drawing
# IAM tables, `${...}`), so it goes in a fenced block, inside a collapsed
# <details>. A tilde fence can't collide with backticks in the output. The body
# stays well under GitHub's 65536-character comment limit, cut at a line
# boundary so the fence still closes. The full output also goes to stdout, for
# the job log.
#
# `--no-change-set`: the diff role can only read stack templates (ci_stack.py).
#
# Usage: scripts/cdk_diff_comment.sh <dev|prod> <output.md>
#   Run with AWS credentials and the env's EnvConfig variables set; the working
#   directory doesn't matter.
set -euo pipefail

if [ "$#" -ne 2 ] || { [ "$1" != dev ] && [ "$1" != prod ]; }; then
    echo "Usage: $0 <dev|prod> <output.md>" >&2
    exit 2
fi
env_name="$1"
# Absolute, since the diff runs from infra/. The file needn't exist yet.
out="$(cd "$(dirname "$2")" && pwd)/$(basename "$2")"
limit=60000

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
raw="$(mktemp)"
trap 'rm -f "$raw"' EXIT

# A failed diff is still worth posting: the error is what the reviewer needs.
(cd "$repo_root/infra" &&
    npx --yes aws-cdk@2 diff --context "env=$env_name" --no-change-set --no-color) \
    >"$raw" 2>&1 || true
cat "$raw"

{
    echo "### \`cdk diff\` against $env_name"
    echo
    echo "<details><summary>Show diff</summary>"
    echo
    echo '~~~~text'
    if [ "$(wc -c <"$raw")" -gt "$limit" ]; then
        head -c "$limit" "$raw" | sed '$d'
        echo '... (truncated; full output is in the job log)'
    else
        cat "$raw"
    fi
    echo '~~~~'
    echo
    echo "</details>"
} >"$out"
