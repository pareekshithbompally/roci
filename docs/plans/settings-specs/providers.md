# Spec: Settings › Providers (from the old app)

Legacy root `legacy/web/src/features/settings/components/` (ProvidersPanel, ProviderDetail, ProviderConnection,
ProviderModels, ProviderStatus, LocalServersSection, OnDeviceDetail, ModelRowMenu); copy in `config/providers.config.ts`,
`localServers.config.ts`, `localModels.config.ts`, `settingsCopy.config.ts`, `modelMenu.config.ts`.

## Landing (fixed order)
- **On this device** (no heading). Footer "Models that run on this device: private, work offline and cost nothing per
  use, at the speed of your hardware." One row: device logo, "On this device" → On this device page.
- **"Cloud"**. Footer "Hosted models, reached with your own API key and paid to the provider per use. The fastest and
  most capable; your key stays encrypted on this device." Rows in order: OpenAI, Anthropic, Gemini, OpenRouter, Mistral
  AI, Groq, Deepgram, ElevenLabs (then other saved non-local rows). Status (checked in order): inactive "Off" (grey);
  no key "Needs key" (attention); last check failed "Can't connect" (failed); else "On" (ready).
- **"OpenAI-Compatible"**. Footer with rows "OpenAI-compatible servers, local or hosted."; none on Mac "Nothing running?
  Start Ollama or LM Studio, then rescan, or add a server by its address." Rows: app label (else id without `local:`),
  app logo (else `server`), description `host:port` when the app is known; status "Not running" / "1 model" / "N
  models" (unsaved or inactive grey; running ready; saved+active not running attention). Tapping an unsaved detected
  server saves it first. Accent rows "Add Server", "Rescan" (busy while scanning; failure "Couldn’t rescan servers").
- Ollama appears only as a local server (`local:ollama`, port 11434) in the old app.

## Cloud provider page
- Header card: logo + title, switch "Enable {title}" (never disabled), saves `active`.
- Section "Connection": "API Key" (secret, placeholder "Insert API Key"); OpenRouter also "Base URL" (default
  `https://openrouter.ai/api/v1`). Saves as typed; a key/URL change clears `connection_check`. Testable providers
  (openai, anthropic, gemini, mistral, groq, openrouter): row "Status" badge — "Not set up" / "Not tested" /
  "Checking…" / "Connected · N models" / "Failed" / saved "Connected · N models · tested {relative}" / "Failed · tested
  {relative}"; accent row "Test Connection". Footer: each setting's help (links) then the failure message, or "Add the
  base URL and API key, then Test." / "Add your API key, then Test.", else "Checks your key by listing {title}'s
  models." Help copy per provider: `providers.config.ts` (:39 OpenAI, :63 Anthropic, :92 Gemini, :115/:128
  OpenRouter, :150 Mistral, :173 Groq, :196 Deepgram, :219 ElevenLabs).
- Test success saves `connection_check {ok:true, at, models:n}` and merges reports into saved models; failure saves
  `{ok:false, at, message}`. Messages: 401 "Authentication failed: API key is required or invalid for {provider}"; 403
  "Access forbidden: Check your API key permissions for {provider}"; 404 "Models endpoint not found for {provider}.
  Check the base URL configuration."; network "Cannot connect to {provider} at {baseUrl}. Please check that the service
  is running and accessible."
- Section "Models", footer "Models you add here appear in Roci’s model pickers." Rows: model logo, display name
  (displayName || name || id), its capabilities as the grey line "Text, Image → Audio · Tools, Thinking"
  (`CapabilityWords.line`; "(estimated)" after a guessed one), trailing ⋯ menu. Accent "Add Model": searchable list (title "Add Model", search "Search
  models…"; runs Test first if untested/failed); not-yet-added models with `CapabilityIcons` (takes → gives · can); when the typed name isn't listed a
  group "Not in the provider’s list" with "Add “{name}”"; empty "Type the model’s name, as Browse Models lists it" /
  "Loading models…" / error / "No models found". Adds `{id, name:id, reported}`. Deepgram/ElevenLabs: seeded list
  (`config/modelSeed.config.ts:27-45`) + any typed name, no Test. Accent "Browse Models" (external) → explore URL.

## Local server page (Ollama, LM Studio, llama.cpp, vLLM, Jan, KoboldCpp, custom)
- Known ports (Mac scan): ollama 11434, lmstudio 1234, vllm 8000 (`/version`), jan 1337, llamacpp 8080 (`/props`),
  koboldcpp 5001 (`/api/extra/version`); base `http://127.0.0.1:{port}/v1`.
- Header card: logo, title, switch "Enable {title}", description `host:port` (known app).
- "Server app" picker for servers not on a known port: Llama, llama.cpp, Ollama, LM Studio, vLLM, Jan, KoboldCpp,
  SGLang, Other → `server_app`.
- "Connection": "API Key" (value/placeholder `local`), "Base URL"; footer "Local servers ignore this unless started
  with a key. Replace it if yours requires one. OpenAI-compatible endpoint of the server on this Mac." No Test rows.
- "Models": synced from the live probe (rescan keeps renames/overrides, adds new, drops gone); ⋯ menu; no Add/Browse.

## Add Server (sheet)
- Title "Add Server"; row "Address" (URL, prefilled `http://localhost:`); footer "Roci asks the server for its models
  before saving it, so a typo or a server that isn’t running is caught here." Submit "Add Server" ("Connecting…").
  Errors: `"{input}" isn't a valid address.`; "A server on another computer needs an https:// address, such as the one
  tailscale serve gives it."; `No OpenAI-compatible server answered at {baseUrl}.`; "Could not add that server".
  Normalise: no scheme → http (loopback) / https; no path → `/v1`. Already saved → open it. Saves `local:{host:port}`,
  active, key `local`, synced models.

## On this device page
- Section "Built in": Apple Intelligence (switch "Use Apple Intelligence", footer "Uses Apple’s on-device Foundation
  Models. Nothing leaves this device." + availability note: "Apple Intelligence is off in System Settings › Apple
  Intelligence & Siri." / "This Mac doesn’t support Apple Intelligence." / "The Apple Intelligence model is still
  downloading. Try again soon." / "Apple Intelligence is unavailable right now."; off in Settings → opens System
  Settings) → `appleIntelligenceIntegration`. "macOS voices" status "Built in", footer "Read aloud can speak with the
  voices the system ships."
- Sections "Chat", "Transcription", "Speech", "Search" (empty hidden): maker logo, name (+chips installed chat), size
  ("731.4 MB"), action Download / "■ {n}%" ("Preparing…") cancels / Delete. Delete confirm "Delete {name}?", "Frees
  {size}. You can download it again anytime.", "Delete". Cancel keeps the partial file (Download resumes). Done/failed
  in place ("{name} didn't download" + error).
- Model directory (Mac): row "Model directory", description path or "Roci’s folder"; buttons "Use Roci’s Folder"
  (when custom), "Choose…" (folder picker "Choose a model directory"); footer "Where downloaded models are stored.
  Choose a Hugging Face cache (~/.cache/huggingface/hub) to share models with other apps; Roci uses only the model files
  it lists there."; refused "Roci can’t use that folder. Check that it exists and that Roci may read and write it."
- Section "Memory": "Free unused models after" 1/2/5/15 minutes/Never (default 5) → `modelIdleMinutes`; Mac: "Memory to
  Keep Free" 512 MB/1/2/4 GB (1024), "Prompt Cache" Off/512 MB…8 GB per model (1024), "Models at Once" One/Two/Three/As
  Many as Fit (0) → `onDeviceEngine {memoryMarginMib, cacheRamMib, modelsMax}`; restart row "On-Device Engine" ("Restart
  to apply", "Restart"). Footer "Models load when first used. Keeping them longer avoids the wait to load again;
  freeing them sooner returns memory. Roci keeps this much memory free for other apps, unloading the model used longest
  ago when a new one needs room. The prompt cache keeps recent chats ready, so going back to one doesn’t mean reading it
  again."

## Model ⋯ menu
"Rename…"; separator; section "Takes" with checks "Image", "Audio", "PDF"; section "Gives" with checks "Text",
"Image", "Audio"; section "Can" with checks "Tool calling", "Thinking" (each saves the opposite of what the model
shows into `overrides`; Gives adds `textOutput`, `imageOutput`, `audioOutput` beside the old keys); separator; "Remove Model…" (destructive). Rename sheet "Rename" (placeholder id; empty clears
displayName), "Save". Remove confirm "Remove {name}?", "It leaves your model pickers. You can add it again any time.",
"Remove".

## Data
Row `{provider, active, apiKey, baseUrl, data}`; data `{settings[], models[{id, name, displayName, reported,
overrides, price}], explore_models_url, server_app, connection_check{ok, at, models, message}}`.
**`saveProvider` replaces the whole row** — always send the full row.

## Backend gaps
Not exported: local provider make/sync (`openai_compatible.rs:612-650`), Add Server probe, seeded models, idle minutes
effect (`models::set_idle_minutes`), engine configure/restart/pending (`llama_server.rs:144-160`). Apple Intelligence
availability is a platform adapter (`OnDeviceModel.availability()`).
