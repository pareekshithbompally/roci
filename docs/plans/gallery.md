# Plan: Gallery screen (Swift)

Status: approved 2026-12-09; built end to end, awaiting the first build (see the end). Mock: `docs/plans/gallery-mock.html`.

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

## Media model (2026-12-09, after the structural audit)
One path from storage to screen for everything a tool makes, images and audio alike:

| Layer | What |
|---|---|
| Storage | One `assets` row per file. Kinds: `image`, `audio` (a tool's), `speech` (Read Aloud saves); constants in `core::library::assets`. The app path is the key a chat stores and claims. |
| Facts | One stored shape per kind: `ImageFacts` (prompt, provider, model, aspect ratio) and `AudioFacts` (text), in `core::library::gallery`. |
| Writer | `core::library::save_file`: writes the file and the row, removes the file if the row fails. Tools use it through `ai::providers::save_media_asset`; Save audio uses it directly. |
| Reply | `ToolResultMeta.media: [ToolMedia]` (kind, path, type, alt, length). Old chats' single `image` is read as media by `ToolResultMeta::read_stored`, the one reader of stored meta; a chat claims its files through it too. |
| MCP | `McpToolOutput.media` keeps images and audio (it used to keep images only). |
| Audio tool | `generate_audio` speaks with the Read Aloud engine and voice (`render_speech`), so system voices, voice models and cloud voices all work. It is a Tools menu switch (`audioGeneration`, on by default). |
| Gallery | Images: `image`. Audio: `audio` and `speech`. Rust says whether each item can be deleted (kept ones can; a chat's go with its chat). `get_gallery_item(path)` opens any image's page. |
| Screen | `ReplyMedia`: an image is the kit's `ImageTile` (natural shape, 320 pt) and opens the image page; audio is the kit's `AudioClipPlayer`. The image page is a pushed page like a document: Back returns to where it was opened. |
| Deletion | A chat's files go with the chat (cascade, purge queue, drain). Kept speech is deleted from the Gallery. |

Save audio (parity P571): the reply bar's waveform button calls `save_speech`, which renders the answer in the Read Aloud voice and keeps it (`SPEECH_KIND`, `AudioFacts`) through the same writer, `core::library::save_file`; it appears in Gallery › Audio and can be deleted there.

## Status (2026-12-09)
Written and committed, not yet built:
- Rust: Gallery list and count, each image crediting its model as Default Models names it, the `AssetsChanged`
  event, and the bridge calls. The old generic listing is gone.
- Swift:
  - client, local client and mock (with demo images and a recording);
  - kit: `GridPage`, `TileGrid`, `ImageTile`, `Thumbnails`, `listChrome`, `Clipboard.copy(file:)`;
  - Gallery screen and image page;
  - shell: `Destination.image(id:)` pushed like a document.
- Still to do:
  - one build;
  - `cargo test -p roci-core gallery`;
  - the design audit, including snapshots for the new kit previews.
