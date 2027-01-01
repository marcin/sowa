#!/usr/bin/env bash
# Jeden komentarz w PR, poprawiany przy każdym pushu: komentarz.sh ZNACZNIK PLIK
# ZNACZNIK to komentarz HTML, po którym poznajemy swój wpis. Gdy PLIKU nie ma, poprzedni komentarz znika.
set -euo pipefail
marker=$1 file=$2
pr=$(jq -r .pull_request.number "$GITHUB_EVENT_PATH")
comments="repos/$GITHUB_REPOSITORY/issues/comments"
id=$(gh api --paginate "repos/$GITHUB_REPOSITORY/issues/$pr/comments" \
  --jq ".[] | select(.user.login == \"github-actions[bot]\" and (.body | startswith(\"$marker\"))) | .id" | head -1)

if [ ! -f "$file" ]; then
  [ -z "$id" ] || gh api -X DELETE "$comments/$id"
  exit 0
fi

body=$(mktemp)
{ echo "$marker"; cat "$file"; } > "$body"
# GitHub przyjmuje komentarz do 65536 znaków.
if [ "$(wc -c < "$body")" -gt 60000 ]; then
  head -c 60000 "$body" > "$body.cut" && mv "$body.cut" "$body"
  printf '\n```\n\nRaport ucięty, cały jest w logu joba.\n' >> "$body"
fi
if [ -n "$id" ]; then
  gh api -X PATCH "$comments/$id" -F body=@"$body" > /dev/null
else
  gh api "repos/$GITHUB_REPOSITORY/issues/$pr/comments" -F body=@"$body" > /dev/null
fi
