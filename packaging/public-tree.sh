#!/bin/bash
# Makes the branch `public`: the committed source of the current branch without the files in packaging/not-public.txt.
# That branch is what goes to GitHub (git push ... public:main). The current branch and the working folder are not touched.
#
#   bash packaging/public-tree.sh
#
# Each run adds one commit on top of the last `public` commit, only when something changed. Its author is the GitHub
# identity of the owner, set for this command only; no git setting is changed.
set -euo pipefail
cd "$(dirname "$0")/.."
stop() { printf 'Stopped: %s\n' "$*" >&2; exit 1; }

[ -z "$(git status --porcelain --untracked-files=no)" ] || stop "Commit your changes first: the public branch is made from the last commit"
version=$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -1)
source=$(git rev-parse HEAD)

index=$(mktemp)
trap 'rm -f "$index"' EXIT
export GIT_INDEX_FILE=$index
git read-tree "$source"
while IFS= read -r spec; do
  case $spec in '' | '#'*) continue ;; esac
  git rm -r -q --cached --ignore-unmatch -- "$spec"
done < packaging/not-public.txt
tree=$(git write-tree)
unset GIT_INDEX_FILE

# Nothing private may be left: the words in packaging/private-words.txt, one per line. That file is in
# not-public.txt, so the words themselves never go public.
words=()
if [ -f packaging/private-words.txt ]; then
  while IFS= read -r w; do [ -z "$w" ] || words+=(-e "$w"); done < <(tr -d '\r' < packaging/private-words.txt)
fi
if [ ${#words[@]} -gt 0 ] && git grep -q -i -I -F "${words[@]}" "$tree" -- ':!THIRD-PARTY-LICENSES.txt'; then
  git grep -n -i -I -F "${words[@]}" "$tree" -- ':!THIRD-PARTY-LICENSES.txt' | head >&2
  stop "Private text in the public tree. Add the file to packaging/not-public.txt or change it"
fi

parent=$(git rev-parse -q --verify refs/heads/public || true)
if [ -n "$parent" ] && [ "$(git rev-parse "$parent^{tree}")" = "$tree" ]; then
  echo "public is already up to date: $(git rev-parse --short "$parent")"
  exit 0
fi
message="MikroTik Web Overseer $version

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
export GIT_AUTHOR_NAME=Urajmal GIT_AUTHOR_EMAIL=81016616+Urajmal@users.noreply.github.com
export GIT_COMMITTER_NAME=Urajmal GIT_COMMITTER_EMAIL=81016616+Urajmal@users.noreply.github.com
commit=$(git commit-tree "$tree" ${parent:+-p "$parent"} -m "$message")
git update-ref refs/heads/public "$commit" ${parent:+"$parent"}
echo "public is now $(git rev-parse --short "$commit"): $version, $(git ls-tree -r --name-only "$commit" | wc -l) files, made from $(git rev-parse --short "$source")"
