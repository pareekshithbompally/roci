#!/usr/bin/env bash
# The design audit (docs/adr/0025, docs/design-system.md). Fails on the first problem:
#   1. lint      SwiftLint's design rules: sizes, colours, fonts, radii and animations only from UI/Theme; one
#                EmptyState; native menus; screens through Page; and swift-format (.swift-format).
#   2. previews  every view in UI/Components has #Previews (the gallery and the snapshots come from them).
#   3. snapshots each preview rendered and compared with its approved image (Prefire on swift-snapshot-testing).
#   4. a11y      Apple's accessibility audit on each screen of the app in --mock mode (contrast, clipped text, hit
#                areas, labels).
# Usage: scripts/audit-design.sh [lint|previews|snapshots|a11y]   (no argument: all four)
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"
STEP="${1:-all}"

lint() {
  echo "audit: lint"
  swiftlint lint --strict --quiet
  # Formatting, by the committed .swift-format (the generated Bindings are left as UniFFI writes them).
  local warnings
  warnings="$(swift format lint -r app/Sources macos/App macos/Platform macos/UITests macos/Gallery 2>&1 \
    | grep -v 'Sources/Bindings/' || true)"
  if [[ -n "$warnings" ]]; then
    echo "$warnings" >&2
    echo "audit: swift-format found issues (fix: swift format --in-place <file>)" >&2
    return 1
  fi
}

previews() {
  echo "audit: previews"
  local missing=0
  while IFS= read -r file; do
    if grep -qE "^(public )?struct [A-Za-z]+(<[^>]*>)?: View" "$file" && ! grep -q "#Preview" "$file"; then
      echo "audit: no #Preview in $file" >&2
      missing=1
    fi
  done < <(find app/Sources/UI/Components -name '*.swift')
  return "$missing"
}

snapshots() {
  echo "audit: snapshots"
  (cd app && swift test --filter UIComponentTests 2>&1 | grep -vE "ld: warning" | tail -20)
  (cd app && swift test --filter UIComponentTests >/dev/null 2>&1)
}

a11y() {
  echo "audit: accessibility"
  scripts/build-macos.sh --project-only >/dev/null
  xcodebuild -project macos/Mac.xcodeproj -scheme Mac -destination "platform=macOS,arch=arm64" \
    -derivedDataPath "${CARGO_TARGET_DIR:-$ROOT_DIR/target}/xcode" -only-testing:MacUITests/AccessibilityAuditUITests \
    -quiet test
}

case "$STEP" in
  lint) lint ;;
  previews) previews ;;
  snapshots) snapshots ;;
  a11y) a11y ;;
  all) lint && previews && snapshots && a11y ;;
  *) echo "usage: $0 [lint|previews|snapshots|a11y]" >&2; exit 2 ;;
esac
echo "audit: passed ($STEP)"
