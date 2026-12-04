# Spec: Storage and Analytics (from the old app)

Legacy root `legacy/web/src/`. `—` is shown for any figure still loading.

## Storage (Data group; art `storage`)

Sections in order: Location, How Long to Keep, Space, Search Index, Model Catalog.

### Location (`StorageLocationSection.tsx`)
- Heading "Location". Error footer only: "Unable to resolve storage location."
- One row: leading folder symbol; title = the data folder path as one-line code (`—` loading); trailing Copy button
  (tooltip "Copy path"; Copy → check after copying) and Show in Finder button (Finder's icon; label "Show in Finder";
  failure: "Couldn't show the file in Finder").
- Swift: path = `BackendSetup.appData` (no client getter). Reveal = platform (NSWorkspace).

### How Long to Keep (`storage.config.ts:22-41`, `StoragePanel.tsx:39-82`)
- Heading "How Long to Keep". Footer "Older items are removed automatically. Meetings still recording or transcribing
  are never removed."
- Rows (id · label · noun · Delete All removes):
  - meetings · Meetings · meeting · "every meeting with its transcript, summary, notes, to-dos and audio"
  - recording · Recordings · recording · "the audio of every meeting; the meetings and their transcripts stay"
  - chats · Chats · chat · "every chat with its images, speech and attachments"
  - image · Images · image · "every image made in chat; the chats stay"
  - dictations · Dictations · dictation · "every dictation"
- Row description: meetings/chats/dictations "12 meetings" (locale count + noun, plural s unless 1); recording/image
  "31 recordings · 82.4 MB" (count + bytes of that asset kind; decimal file size, 1 fraction digit); no entry →
  "0 recordings".
- Control: menu, a11y "Keep meetings" (`Keep {label lowercased}`): "30 days", "90 days", "120 days", "Forever";
  divider; "Delete All…" (action, never stored). Default Forever (class absent).
- Forever removes the class key. A period ≥ current saves at once; shorter (or from Forever) confirms first:
  title "Delete {label lowercased} older than {N days}?", body "Older ones are removed now, and from now on as they
  reach that age. This can’t be undone.", button "Delete" (destructive).
- Delete All… confirms: title "Delete all {label lowercased}?", body "This removes {deletes}. It can’t be undone.",
  button "Delete" (destructive); runs purge with `{class: 0}`. Optimistic figures; failure "Couldn’t delete it.
  Nothing was removed."
- Setting `storageRetention` = `{class: days}`; classes meetings|chats|dictations|recording|image|speech|video|file;
  absent = forever. Applying: `purgeStorage(keepDays:)` → `PurgeResult{…, nextDueAt}` at launch, on change, and on a
  timer to `nextDueAt` (capped 2^31−1 ms); then refresh lists. Rust doesn't schedule — the app must.
- Figures: `getStorageUsage()` → `StorageUsage{meetings, chats, dictations, assets:[{kind,count,bytes}],
  databaseBytes, cacheBytes, modelsBytes}`.

### Space
- Heading "Space". Rows (muted figures): "Database" (databaseBytes); "Cache" with description "Temporary audio and
  downloaded data; rebuilt when needed." (cacheBytes) and button "Clear Cache" → confirm title "Clear the cache?",
  body "Temporary files are removed and fetched again when needed.", button "Delete" (destructive), optimistic 0;
  "Downloaded Models" (modelsBytes); "Total" (sum of assets + database + cache + models, normal tone).
- Clear cache: old app deleted files in `<appData>/cache/{audio,api,open}`. No backend export (MISSING).

### Search Index (`SearchIndexSection.tsx`, `settingsCopy.config.ts:63-78`)
- Heading "Search Index". Footer "Rebuild All wipes and re-indexes every meeting and chat."
- Rows Meetings / Chats: description "{indexed} of {total} indexed · {n} transcript pieces" ("chat pieces");
  status badge "Synced" (indexed ≥ total) else "Stale"; button "Re-index Meetings"/"Re-index Chats", "Indexing…"
  while running, disabled while any scope runs.
- Accent row "Rebuild All" ("Rebuilding…") → confirm title "Rebuild the search index?", body "Clears and re-indexes
  every meeting and chat. This can take a while.", button "Rebuild" (destructive).
- Failures: "Couldn’t re-index meetings" / "Couldn’t re-index chats" / "Couldn’t rebuild the index". Re-read stats after.
- Swift: `getIndexStats()`, `countItems()`, `rebuildIndex(.all/.meetings/.chats)`, events `.indexProgressed`,
  `.indexRebuilt`.

### Model Catalog
- Heading "Model Catalog". Footer "Model abilities, context sizes and prices come from models.dev."
- Row "models.dev", button "Refresh Catalog" (busy while fetching). Success "Model catalog updated", failure
  "Couldn’t reach models.dev". Rust `ModelsDev::fetch_catalog` exists, not exported (MISSING).

## Analytics (pane id `usage`, Data group; art `usage`)

State (not saved): period week|month|all (default week), offset ≥ 0 (default 0; period change resets), split
model|useCase (default model). Use-case names: chat "Chat", image "Images", summary "Summaries", transcription
"Transcription", readAloud "Read aloud"; others as recorded.

### Controls
- Segmented "Period": "Week" · "Month" · "All". Stepper (hidden for All): ‹ "Earlier" / › "Later" (Later disabled at
  0). Label: "This Week"/"This Month" (0), "Last Week"/"Last Month" (1), else "2 – 8 Nov" / "October 2026"; All →
  "All Time".
- Windows: week = calendar week from `Calendar.current.firstWeekday`, local, day buckets incl. future days; month =
  calendar month by day; all = until start of tomorrow, month buckets from month of `firstAt`. Empty buckets zero.
  Averages ÷ buckets started so far (≥1). Previous window = offset+1 (none for All).
- States: loading (previous data kept while a new window loads); error "Couldn’t load usage"; empty (chart.pie):
  All → "No usage yet. Start a chat or transcribe a recording to see it here."; else "No usage in this period."
  (empty = no summary or totalCalls 0).
- Lead measure: cost if totalCost > 0, else requests.

### A. Lead card
- Heading "Cost"/"Requests". Footer (cost, unpricedCalls > 0): "1 call has no price" / "N calls have no price".
- Caption "Daily Average"/"Monthly Average" (or the picked bucket's long date "Mon 10 Nov" / "October 2026");
  display figure = total ÷ elapsed buckets (or picked value).
- Stacked bar chart, 200 tall: x labels weekday "Mon" (week), "18 Nov" (month), "Oct" (all). Top 5 parts (models or
  use cases by split) in chart colours 1–5, largest at base; the rest one "Other" layer when non-zero. Tap a bar to
  pick; tap again clears.
- Legend: each layer name + value (period sum or picked value).
- Rows: no pick → "Total Cost"/"Total Requests"; plus "{pct} more|less than the {week|month} before" when previous is
  non-zero (0 decimals). Pick → accent row "Show All" (clears).

### B. Most Used
- Heading "Most Used"; accessory link "Show Use Cases" / "Show Models" toggles split (chart and list).
- Rows sorted by lead measure (other breaks ties); picked day → that day's parts. Row: icon, name, meter (share of
  top, in its colour), value (cost, or "No price" when cost 0 with unpriced calls; or request count). Tap → part page.
  Model names without org prefix. 5 rows then accent "Show More"/"Show Less". Empty: "No usage in this period."

### C. Requests (only when lead is cost)
- Heading "Requests". Caption average, display figure average requests, single-layer chart (colour 1, "Requests").
  Rows "Busiest Day"/"Busiest Month" → "{long date} · {count}" (if any); "Total Requests".

### D. Tokens
- Heading "Tokens". Caption average; figure (input+output) ÷ elapsed buckets; helper "{in} in · {out} out · {pct}
  cached" (cached only when input > 0: cacheRead ÷ input). Row "Total Tokens".

### E. Links (no heading)
- "Tools the AI Used" (value byTool.count) → Tools page. "Prices" (value "{n} without a price", empty when 0) →
  Prices page.

### Formats
- Cost USD 2 decimals; 0 < v < 0.01 → 2 significant digits ("$0.0042"); axis 0–3 decimals. Counts grouped
  integers. Tokens compact 1 decimal ("254K", "1.2M"). Durations "171 ms" (<1 s) else "1.5 sec". Relative time for
  last used.

### Part page (title = part name)
- Same period/offset. States: loading; error "Couldn’t load usage"; empty (chart.pie) "No usage in this period.".
- Section "Cost"/"Requests": figure = part value; single-layer chart in part colour; row "Daily Average"/"Monthly
  Average".
- Section "Used For" (model) / "Models" (use case) when pairs exist: rows from byModelUseCase, icon + meter + value;
  not tappable.
- Section "Info": model → "Provider" ("{Title} (local)" for local servers), "Requests", "Tokens" ("X in · Y out"),
  "Audio" (if audioSeconds > 0), "Cost per Request" (or "No price"), "Price" (if known: "$in / $out" per 1M, or the
  per-minute rate). Use case → "Requests", "Tokens", "Cost per Request".
- Icons: use cases chat bubble, image photo, summary quote, transcription captions, else sparkles; models their logo.

### Tools page
- States: loading; error. Table (search "Search tools"; default sort Calls desc): Tool (icon + sentence-case name) ·
  Calls · Failed · Avg time (ms/sec, `—`) · Last used (relative, muted). Empty "No tool calls in this period.";
  no match "Nothing matches.".

### Prices page
- States: loading; empty (chart.pie) "No paid models yet. Models you use and add show here.".
- Footer "Prices per million tokens, and per minute of audio for speech billed by the minute. A price you set is used
  instead of models.dev’s and also prices that model’s earlier calls."
- Table: search "Search models or providers"; filter "Show": All / No price / Yours. Columns: Model (icon, name,
  caption "{Provider} · {source}"; source You / models.dev / Free / No price (warning tone)) · Input $ / 1M · Output
  $ / 1M · Audio $ / min (yours else catalog; `—`; primary tone when yours) · "Edit…" (saved, not free). "Nothing
  matches.".
- Rows: every model in the all-time summary, then models on active providers whose source is own or unknown. Source
  order free → own → catalog → unknown.
- Price form: title model name; section "Price" (same footer); fields "Input $ / 1M", "Output $ / 1M", "Audio $ /
  min" (placeholder "None", prefilled yours else catalog); "Save" disabled unless changed and valid (leading $ ok;
  input and output together or both empty; all empty = clear); aside "Use models.dev Price" when yours exists (clears).
- Saving: provider's saved model `price {inputPer1M, outputPer1M, perMinute?}` via `saveProvider`; then
  `priceUnpricedUsage(provider:model:price:)` when not null.

### Swift client
- `summarizeUsage(UsageQuery{sinceAt, untilAt, bucket .day/.month})` → `UsageSummary` (totals, byProviderModel,
  byCategory, byTool, trend, trendByModel, trendByUseCase, byModelUseCase). Queries: current (with bucket), previous
  (no bucket), `{}` all-time.
- MISSING exports: catalog price for a model (`Catalog::get_pricing`, `find_model_price`), runs-locally
  (`runs_locally`), saved price getter/setter on ProviderData.
