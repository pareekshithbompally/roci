# Plan: Gallery screen (Swift)

Status: approved 2026-12-09; Rust layer done, Swift handed off (see the end). Mock: `docs/plans/gallery-mock.html`.

## What the old app did (legacy/web/src/features/gallery)
- A folder switch: Images / Audio / Video. The header showed "12 images".
- Day groups (Today, Yesterday, dates), newest first, 60 per page, more on scroll.
- Images: a grid of rounded 512 px thumbnails, 3–6 per row. A tile opened a viewer with the prompt, model badge,
  aspect ratio, date and "Open chat".
- Audio: cards for replies saved from Read Aloud (text, player, time, length, Delete after a confirm).
- Video: an empty folder; nothing ever made video.
- Images had no Delete: they belong to their chat and go with it.

## What already exists
- **DB** `assets` (one table for every kept file): `id, kind (image|speech|video|recording|file), path, preview_path,
  meeting_id, chat_id, duration_seconds, meta (JSON), created_at, kept`. Index `idx_assets_listing (kind, kept,
  created_at DESC, id DESC)`, so a Gallery page is one index read. A delete queues the file and its preview for removal.
- **Image meta** (written by `generate_image`, `crates/ai/src/providers.rs`): `prompt, provider, model, aspectRatio`.
  The image is unclaimed until the chat save claims it (`chat_id`); deleting the chat deletes the image.
- **Rust API and FFI**: `list_assets(kind, kept, before, limit)`, `count_assets(kind, kept)`,
  `delete_asset(id)` (kept rows only). Swift has `BackendClient.listAssets / countAssets / deleteAsset` and `Asset`.
- **Swift shell**: `.library` destination, sidebar row "Gallery", palette "Go to Gallery"; the screen is an
  `EmptyState` placeholder.
- **Kit**: `DestinationPage(width: .wide)` (1040 column), `PageGroup` (day labels pinned), `Paging`,
  `ListFilterMenu`, `ListNote`, `ModelBadge`, `AudioPlayerBar`, `EmptyState`, `CopyButton`.
- **design-system §7**: Gallery = subtitle "N items", grid in day groups, filter menu Kind, no floating button.

## Gaps
1. **No thumbnails for new images.** `save_image_asset` writes `preview_path: None`. Old images have one (moved in at
   v17).
2. **Meta is a raw JSON string** across FFI. Swift would parse Rust's private format.
3. **No event** when an image is made or a kept file is deleted, so an open Gallery would go stale.
   `FileAdded` covers only kind `file`.
4. **Nothing writes kept speech yet.** "Save audio" (parity P571) isn't ported. Audio shows old app data only until it is.
5. **Nothing makes video**, in the old app or the new one.
6. **Chat doesn't render the generated image yet.** `ToolResultMeta.image` is unused, so "Open chat" lands on a
   chat that doesn't show the image. This is a separate chat item, listed so it isn't lost.

## Rust (small)
- `api::gallery`: `list_gallery(kind, before, limit) -> Vec<GalleryItem>` and `count_gallery(kind)`. Images are all
  rows; speech is kept rows only (the old rule, owned here, not in Swift).
- `GalleryItem { id, kind, path, preview_path, chat_id, created_at, duration_seconds, image: Option<ImageFacts>,
  text: Option<String> }`, with `ImageFacts { prompt, provider, model, aspect_ratio }` read from `meta` in Rust.
- `Event::AssetsChanged { kind }`, emitted by `create_asset` and `delete_asset`. A chat's images go with
  `ChatDeleted`, which already exists.
- No thumbnail writer: the Mac makes thumbnails (below).

## Swift
- `Features/Gallery/`: `GalleryView`, `GalleryViewModel`, `GalleryCopy`, `ImagePage`.
- `GalleryView`:
  - frame: `DestinationPage(width: .wide, paging:)`; subtitle "128 images" via `navigationSubtitle`;
    `ListFilterMenu` with Kind (Images, Audio);
  - body: `PageGroup` per day; inside each, a `LazyVGrid` of tiles (Images) or rows (Audio).
- Images:
  - Tiles are square, the photo cropped to fill (as Photos does), 8 apart, about 160 pt wide: 6 per row in the
    wide column, 3 on a narrow window.
  - Click selects; double-click or Return opens. ←→↑↓ move. Space opens Quick Look on the original.
  - ⌘C copies the image; drag gives the file. The context menu has Open Chat, Copy, Share…, Show in Finder.
  - There is no Delete: an image is its chat's.
- Image page:
  - It drills in on the detail's stack (as a document does); Back returns.
  - The image is fitted in the wide column. Under it, one `ContentCard`: the prompt (prose), then `ModelBadge`,
    "16:9 · 9 Dec, 14:02".
  - Toolbar: Open Chat, Share, ⋯ (Copy, Save As…, Show in Finder). ←→ steps through the loaded images.
- Audio:
  - Column rows in day groups: the reply's first line, its length, its time.
  - Click opens the row in place (as Dictations does), with `AudioPlayerBar`, Copy text and Delete…
    (`confirmationDialog`).
- Thumbnails come from a small `Thumbnails` cache in `UI`. It reads `preview_path` when present, else asks Quick Look
  (`QLThumbnailGenerator`, as the composer's attachment chips already do) at 2× the tile, in an `NSCache`. Nothing is
  written to disk, so nothing needs sweeping.
- One continuous scroll: a busy day is just more rows under its pinned label. There is no "view more" per day.
- Kit (shared-kit rule): `ImageTile` (square, cropped, rounded `Radius.medium`, hover, copper selection ring),
  `TileGrid` (adaptive about 150 pt; 3 columns when compact) and `GridPage`. `GridPage` is `ListPage`'s sibling: the
  same phases, wide column, and the same chrome (one `listChrome(count:filters:)` modifier both use).
- Empty, per kind: "Images you make in chat appear here." / "Replies you save from Read Aloud appear here."
  Loading shows placeholder tiles; a failure shows "Couldn't load the gallery".
- Listens for `AssetsChanged(kind)` and `ChatDeleted`, and reloads the first page.
- `MockClient`: about 40 images over 4 days and 3 speech rows, for previews and snapshots.

## Decisions to approve
| # | Question | Recommendation |
|---|---|---|
| 1 | Kinds | Images and Audio only; Video hidden until something makes video |
| 2 | Opening an image | Drill in to an image page (prompt, model, Open Chat); Space = Quick Look |
| 3 | Delete images | No; an image goes with its chat (old rule) |
| 4 | Thumbnails | Made on the Mac, in memory (Quick Look); no new files, no Rust image code |
| 5 | Meta | Typed in Rust (`ImageFacts`); Swift parses no JSON |
| 6 | Search | None in v1 (the old app had none); prompts could be searched later |
| 7 | Mixed "All" kind | No: a grid and a list don't share a day group |

## Order
1. Rust: `gallery` API, typed facts, `AssetsChanged`; tests on the paging rule and the facts.
2. FFI and bindings; `BackendClient` and `MockClient`.
3. Kit: `ImageTile`, `TileGrid`, `GridPage`, `Thumbnails`.
4. Feature: Gallery (Images, Audio), image page, keys, context menu; shell wiring.
5. One build, snapshots light and dark, regular and compact.

## Hand-off (2026-12-09)
The meetings session had uncommitted edits in every shared file Gallery hooks into. So this session committed only
what builds on its own, and did not build.

Done and committed:
- `core::library::gallery`: `GalleryKind`, `ImageFacts`, `GalleryItem`, `list_gallery`, `count_gallery`, and one
  test (the paging rule, kept-only speech, typed facts, unreadable meta).
- `api`: `Backend::list_gallery` and `count_gallery`; the types are exported in `api::types`.
- `ffi/types/library.rs`: the `GalleryKind`, `ImageFacts` and `GalleryItem` records.
- Swift `Client/Models/GalleryItem.swift` and `Client/Local/GalleryItem+Bindings.swift`. These compile once the
  build regenerates `Bindings.swift`, which `build-macos.sh` does.

Left for the session that builds, in shared files, in this order:
1. `ffi/src/backend.rs`: `list_gallery(kind, before, limit)` and `count_gallery(kind)` in place of `list_assets` and
   `count_assets`. Then remove the API's `list_assets` and `count_assets`, which nothing else uses (`find.rs` calls
   core directly).
2. `core/src/events.rs`: `AssetsChanged { kind }`, sent by `library::create_asset` and `delete_asset`. Add it to
   `AppEvent` and its bindings too.
3. `BackendClient`, `LocalClient`, `MockClient`: `listGallery` and `countGallery` in place of `listAssets` and
   `countAssets`. The mock gets about 40 images over 4 days and 3 speech rows.
4. `UI/Theme/Layout.swift`: `tileMinWidth` (150) and `tileCompactColumns` (3). Then the kit pieces above, each with a
   `#Preview` and approved snapshots; `ListPage` moves onto `listChrome`.
5. `Features/Gallery`: `GalleryCopy`, `GalleryViewModel` (Dictations' paging pattern: 60 a page, a generation
   counter, reload on `AssetsChanged` and `ChatDeleted`), `GalleryView`, `ImagePage`.
6. Shell: `Destination.image(id:)`, pushed like `.document`, with Back returning to Gallery; `.library` shows
   `GalleryView`; `ShellViewModel` owns the `GalleryViewModel`.
7. One build, then `cargo test -p roci-core gallery` and the design audit.
