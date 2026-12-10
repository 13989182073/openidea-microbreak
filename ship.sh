#!/usr/bin/env bash
# Build, test, commit and push to GitHub. Required after every change.
#
# Usage: bash ship.sh "feat(提醒): ..."
set -euo pipefail
cd "$(dirname "$0")"

if [ $# -lt 1 ] || [ -z "${1:-}" ]; then
  echo "usage: bash ship.sh \"<type>(<scope>): <summary>\"" >&2
  exit 2
fi
MESSAGE="$1"

echo "[1/4] build + test"
bash build.sh

echo "[2/4] stage + commit"
git add -A
if git diff --cached --quiet; then
  echo "no changes to commit; working tree clean"
  exit 0
fi
git commit -m "$MESSAGE" -m "Co-Authored-By: Claude Code <noreply@anthropic.com>"
COMMIT="$(git rev-parse --short HEAD)"

echo "[3/4] push GitHub"
if ! git remote get-url origin >/dev/null 2>&1; then
  echo "origin is not configured yet; commit $COMMIT is local" >&2
  exit 3
fi
GIT_TERMINAL_PROMPT=0 git -c http.version=HTTP/1.1 push origin main

echo "[4/4] sync master (fast-forward)"
GIT_TERMINAL_PROMPT=0 git -c http.version=HTTP/1.1 push origin main:master

echo "---"
git log --oneline -1
git status --short
echo "shipped $COMMIT"
