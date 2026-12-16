# 0025. Design is checked by tools, and a design break fails the run

Status: accepted, 2026-12-04

## Context
The Mac app's look drifted screen by screen: sizes invented in views, hand-built menus where macOS has native ones,
components never seen on their own, assets never checked at the size they draw. Reviewing screenshots by eye didn't
catch it. The design system (`docs/design-system.md`) needs checks that run on every change and fail it.

Checked 2026-12-04:
- SwiftLint (realm/SwiftLint): MIT, active, the standard Swift linter; custom regex rules need no plugin.
- SnapshotPreviews (getsentry, 0.20.0): MIT, active; `PreviewGallery` browses every `#Preview` in a running app.
  Its Sentry upload is not used.
- Playbook (playbook-ui) was ruled out: iOS-only, unmaintained since 2024.
- Apple's `XCUIApplication.performAccessibilityAudit()` (Xcode 15+) audits contrast, clipped text, hit areas and
  labels in UI tests.

## Decision
- **Previews are the catalog.** Every public component in `UI` has `#Preview`s for each state it has (empty,
  loading, error, filled, long text; light and dark where it differs). Screens in `Features` preview their states on
  `MockClient`.
- **The gallery:** `app/Sources/Gallery` wraps `PreviewGallery`; the `Gallery` app target (`macos/project.yml`) shows
  it; `scripts/open-gallery.sh` builds and opens it. The shipping app never links it.
- **No image tests** (removed 2026-12-17): approved images went out of date with every design change and caught no bugs.
- **Lint:** `.swiftlint.yml` holds the design rules (no literal sizes, colours, fonts, radii or animations outside
  `UI/Theme`; one `EmptyState`; native menus, no hand-built popover menus) and runs with `--strict`.
- **Accessibility:** a UI test runs `performAccessibilityAudit()` on each screen in `--mock` mode.
- `scripts/audit-design.sh` runs the lint, the preview check and the accessibility audit, and fails on the
  first problem; `scripts/build-macos.sh` runs the lint.
- All of these are development and test tools: nothing of them ships in the app.

## Consequences
A view can't take a size, colour or font from anywhere but the tokens. Updating SnapshotPreviews is a change of the pin.
