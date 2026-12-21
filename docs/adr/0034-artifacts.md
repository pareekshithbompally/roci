# 0034. Artifacts: one web page, kept as one asset with its earlier pages

Status: accepted, 2026-12-21.

## Context
A chat should be able to show a live, interactive page (a visual explainer, a simulation, a small tool) that runs on this Mac, can be changed in place and keeps its identity across changes.

## Decision
- **One kind.** An artifact is one self-contained web page. No typed artifacts with a renderer each: one tool, one storage shape, one renderer.
- **One asset.** It is an `assets` row of kind `artifact` and a file `assets/<name>.html`. The asset id is its id for life; the model and every call name it by that id, and never see a path.
- **The file is the page**, and the only home of the current content. A change keeps the page it replaces as an `artifact_versions` row (schema v30) and raises the version in one transaction, then swaps the new file in. One lock in `core::library::artifacts` covers both steps and a read. If the swap fails the old page is still whole, and anything based on the older version is refused and reads again.
- **A change names the version it is based on.** A stale one is refused with the code `artifact_changed`, not `conflict`, which the app treats as a bug.
- **Restore is an ordinary change.** The chosen page becomes current and the one it replaces is kept, so there is no redo and no pointer to keep right. At most 20 earlier pages are kept.
- **The tool is `roci_artifact`** (`create`, `update`, `read`), always ready, for the chat only. Its result carries the artifact as a third `MediaKind`, so the chat owns the file the way it owns an image.
- **The model changes an artifact with no approval prompt**, including one the user edited. This is the exception to "writes the model proposes need the user's approval": every earlier page is kept and can be restored instead.
- **Four files ship in the app:** the app's own stylesheet (`roci.css`, so plain HTML looks like the app and the model writes little CSS) and three pinned libraries, React 18.3.1, ReactDOM 18.3.1 and Babel standalone 7.29.21, as one list in `core::library::artifacts::runtime`. The tool's description is built from that list and the app reads a file from it by name, so what the model is told and what a page can load cannot drift apart. Nothing else is bundled.
- **The model writes a body; the app frames it.** `runtime::frame_page` adds the doctype, head and stylesheet when a page runs or is exported, so the model spends no tokens on them and cannot leave the stylesheet out. The stylesheet is the component set: every plain element looks right with nothing set, a few classes lay things out (`row`, `grid`, `stat`, `tag`), and colours exist only as named tokens, registered as colours so a canvas can read them. A page that starts `<!doctype` or `<html` is the fallback: used as written, with no stylesheet.
- A page has no network. Exporting writes each library it loads into the page, so the exported file runs on its own.

## Consequences
- Deleting, retention, the unclaimed-file sweep and deletion with a chat need no new code: an artifact is an asset.
- A page is at most 100,000 characters, so a model with a large window can read the whole page it is asked to change.
- Each whole page the model writes or reads stays in the chat's history; the tool steers it to small edits.
- The app is about 3.3 MB larger for the libraries.
- React 18 is the last version with a build a plain script tag loads; moving to a later one means a different way to load it.
