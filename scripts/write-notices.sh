#!/usr/bin/env bash
# Writes THIRD_PARTY_NOTICES.md from the list About › Acknowledgements shows: write-notices.sh [--check].
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
RESOURCES="$ROOT_DIR/app/Sources/Features/Resources"
LIST="$RESOURCES/Acknowledgements.json"
OUT="$ROOT_DIR/THIRD_PARTY_NOTICES.md"

notices() {
  cat <<'EOF'
# Third-Party Notices

Roci includes or depends on the open-source software listed below. Each entry gives the project's licence and source, and its copyright notice where the project states one. The full licence texts follow the list.

Where a project offers a choice of licences, the entry names the one Roci uses.

This file is written from `app/Sources/Features/Resources/Acknowledgements.json` by `scripts/write-notices.sh`. Do not edit it by hand.
EOF
  jq -r '
    .groups[] |
    "\n## \(.title)\n\n\(.description)",
    (.items[] |
      "\n### \(.name)\n\n- Licence: \(.license)\n- Source: <\(.url)>"
      + (if .copyright then "\n- \(.copyright)" else "" end)
      + (if .notice then "\n- \(.notice)" else "" end))
  ' "$LIST"
  printf '\n## Trademarks\n'
  jq -r '.trademarks[] | "\n\(.)"' "$LIST"
  printf '\n## Licence texts\n'
  while IFS= read -r text; do
    printf '\n### %s\n\n```text\n' "$text"
    fold -s -w 100 "$RESOURCES/Licences/$text.txt" | sed 's/ *$//'
    printf '```\n'
  done < <(jq -r '[.groups[].items[].text | select(. != null)] | unique[]' "$LIST")
}

if [[ "${1:-}" == "--check" ]]; then
  diff -q <(notices) "$OUT" >/dev/null || { echo "notices: THIRD_PARTY_NOTICES.md is out of date (run scripts/write-notices.sh)" >&2; exit 1; }
else
  notices >"$OUT"
fi
