#!/usr/bin/env bash
# Makes the public tree from the development tree (PLAN.md D59): the source and the documents
# for users, without the tests and the development documents. One commit on top of main.
#
#   scripts/publish-main.sh <branch> [<message>]
#       makes <branch> from the newest main and what is committed here. Pushes nothing.
#       main is Forgejo's (the remote `forgejo`, where there is one), not the GitHub mirror's.
#
# A new file outside docs/ is public unless DEV_ONLY names it. A new file in docs/ is public
# only when PUBLIC_DOCS names it.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

DEV_ONLY='^(tests/|scripts/|CLAUDE\.md$|HANDOVER\.md$|NOTES\.md$|PLAN\.md$)'
PUBLIC_DOCS='^docs/(sop/[^/]+\.md|app-access\.md|design-philosophy\.md|formats\.md|glossary\.md)$'

branch="${1:-}"
[ -n "$branch" ] || { sed -n '2,10p' "$0" >&2; exit 2; }
[ "$branch" != main ] || { echo "make another branch, look at it, then push it to main" >&2; exit 2; }
message="${2:-Publish the development tree of $(git log -1 --format=%cs)}"

main=origin/main
if git remote | grep -qx forgejo; then main=forgejo/main; fi
git fetch -q "${main%/*}" main:"refs/remotes/$main"

index="$(mktemp)"
trap 'rm -f "$index"' EXIT
export GIT_INDEX_FILE="$index"
git read-tree HEAD
git ls-files | grep -E "$DEV_ONLY|^docs/" | grep -vE "$PUBLIC_DOCS" | git update-index --force-remove --stdin
tree="$(git write-tree)"

# Every document a public document points at is public too.
missing=0
while IFS= read -r doc; do
  while IFS= read -r to; do
    [ -n "$(git ls-tree "$tree" -- "$to")" ] || { echo "$doc points at $to, which is not public" >&2; missing=1; }
  done < <(git show "$tree:$doc" | grep -vE 'MagStudio|Vitalstatistix|MagPlay' | grep -oE '\bdocs/[A-Za-z0-9/_-]+\.md' | sort -u)
done < <(git ls-files '*.md')
[ "$missing" = 0 ] || exit 1

commit="$(git commit-tree "$tree" -p "$main" -m "$message")"
git branch --force "$branch" "$commit"
echo "$branch is $(git rev-parse --short "$commit"): $(git ls-files | wc -l) files (here: $(git ls-tree -r --name-only HEAD | wc -l))"
