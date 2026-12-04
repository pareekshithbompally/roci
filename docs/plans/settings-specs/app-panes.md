# Spec: Notifications, Integrations, Shortcuts, About (from the old app)

Legacy root `legacy/web/src/`. `PermissionAction`: ready → check + "Allowed"; needs-request → button "Allow";
needs-settings → button "Open Settings". Access re-checked when the window regains focus. System Settings panes:
calendars `x-apple.systempreferences:com.apple.preference.security?Privacy_Calendars`, reminders `…?Privacy_Reminders`,
automation `…?Privacy_Automation`, notifications `x-apple.systempreferences:com.apple.Notifications-Settings.extension`.

## Notifications (App group; art `notifications`)
- Section "macOS notifications", footer "Roci notifies you while it is in the background.": row "Allow notifications"
  with PermissionAction (none while unknown/unsupported). Swift: `getNotificationStatus`,
  `requestNotificationPermission`.
- Section "Notify me about": switches (disabled when access needs-settings), setting `notifications` JSON, defaults
  all true, `meetingLeadMinutes` 2:
  - "Meeting reminders" (meetingReminders; calendar) + row "Remind me" menu "1 min before" / "2 min before" / "5 min
    before" / "10 min before" (a11y "Meeting reminder lead time"; dimmed when reminders off)
  - "Detected calls" (detectedCalls; callDetection) — also mutes call detection
  - "Recording ready" (recordingReady)
  - "Hex meetings imported" (hexImports)
  - "Model downloads" (modelDownloads; llamaServer)
  - "Chat replies" (chatReplies)
  - "To-do reminders" (todoReminders)
- Rust honours mutes (`Notifications::is_muted`); meetingLeadMinutes is read by nothing — meeting reminders must be
  scheduled (build it).

## Integrations (App group; art `integrations`)
Group titles "macOS", "Apps", "Coding agents", "URL actions"; each integration its own section. Row 1: the Mac app's
own icon (bundle id), title, switch "Use {title}" (disabled while access unknown/unavailable). Row 2 (on, access
pending): "macOS access" + PermissionAction. Further rows when on and ready. Footer = description (+ deniedHint when
on and needs-settings). Turning on: needs-settings → open pane, switch stays; needs-request → ask; refusal → off.

- **Calendar** (`com.apple.iCal`): "Get notified before meetings and record them." deniedHint "Roci is off in System
  Settings › Privacy & Security › Calendars." Setting `calendarIntegration {enabled}`. On → also ask notifications if
  not determined. Child row "Your upcoming week" + button "View Schedule" (opens Upcoming).
- **Reminders** (`com.apple.reminders`): "Action items in Reminders, kept in sync." deniedHint "… › Reminders."
  Setting `remindersIntegration {enabled, listId}`; on → ensure list titled "Roci", save, sync open to-dos. Child row
  "List" menu (a11y "Reminders list") of reminder lists.
- **Notes** (`com.apple.Notes`): "Save meetings to the “Roci” folder." deniedHint "… › Automation › Notes." Setting
  `appleNotesIntegration {enabled, since}` (since = now ms when turned on). Access via Notes automation.
- **Spotlight** (`com.apple.Spotlight`): "Find meetings from Spotlight (⌘Space)." No permission. `spotlightIntegration`.
- **Hex** (group Apps; `anomaly.hex`): "Hex’s speech models and meetings in Roci. Deleting in Hex keeps Roci’s copy."
  `hexIntegration {enabled}` + `setHexWatch`. Rows: "Hex app" — "Running" or action "Open Hex"; "New meetings" —
  live "Arrive as they finish" / labs-off "Turn on Labs › Meeting finished event in Hex" / else "Waiting for Hex";
  "Meetings" — sync error as description, action "Sync now" ("Syncing…") = catch-up import (build it from
  `listHexMeetings`, `getHexMeeting`, `importMeeting`).
- **Coding agents**: section footer "Coding agents get Roci’s MCP Server."; row MCP logo, "Roci MCP server",
  description error or "Starting" / "1 agent connected" / "N agents connected" / "Ready". Section titled by the agent
  marks (Claude Code, Codex, OpenCode): switch "Add Roci to available agents" (available = installed and no
  problem; on when any registered; disabled when none or pending); descriptions "No supported agent on this Mac:
  Claude Code, Codex or OpenCode." / outdated "Added for a copy of Roci that has moved. Update to fix." + button
  "Update" / on "Added to {names}. Start a new session to use Roci’s tools." / off "Adds Roci’s MCP server to
  {names}."; row "Other agents": "Add a local (stdio) MCP server named “roci” that runs:" + code `command args` +
  copy ("Copy command"). Swift: `getMcpHostStatus` (lacks ready/command/args — command = app executable, arg `mcp`),
  `listCodingAgents`, `registerCodingAgent`, `unregisterCodingAgent`.
- **URL actions** (one card), footer "Links that control Roci from other apps. Open one from Shortcuts, Raycast, Alfred,
  a note or a browser, and Roci does it without you switching to it. Click the copy button beside a link, then paste
  it wherever that app asks for a URL." Rows (code title, description, copy "Copy link"): `roci://record` "Start
  recording. The menu bar icon turns red."; `roci://stop` "Stop recording and transcribe."; `roci://ask?q=` "Ask in a
  new chat. Put the question after q=."; `roci://meeting/<id>` "Open a meeting by its ID."; `roci://show` "Bring up
  Roci."; `roci://settings` "Open Settings." Error "That meeting isn’t in Roci." Handler must be built (onOpenURL).

## Shortcuts (App group; art `shortcuts`) — view only
- Section "In Roci", footer "These work while a Roci window is in front.": ⌘K "Search meetings and chats"; ⌘L "Jump to
  the chat composer"; ⌘N "Start a new chat"; ⌘, "Open settings"; esc "Back to the app from settings". Each row: icon,
  title, KeyCaps.
- Section "Anywhere on Your Mac", footer "These work from any app. Changing shortcuts comes in a later version.":
  ⌥⇧R "Start or stop recording"; ⌥⇧A "Show Roci"; ⌥⇧N "Start a new chat"; ⌥⇧, "Open settings". Global hotkeys must
  be built (none in Swift or Rust). ⌘L must be built.

## About (App group; art `about`)
- Header title "Roci", description "Private meeting notes and AI chat for Mac, iPhone and iPad.", caption "Version
  {v}"; footer: GitHub button "Roci on GitHub" → https://github.com/pareekshithbompally/roci; "Copyright © 2026
  Pareekshith Bompally".
- Section, footer "Run Setup Again shows the first-run steps, including choosing your AI.": "Version" (+ "Check for
  Updates" — with the release step's Sparkle); drill "Acknowledgements"; accent "Run Setup Again" (with onboarding).
- Section "Trademarks" (plain captions): "Apple, the Apple logo, Apple Intelligence, Mac, macOS, iPhone, iPad, iOS and
  iPadOS are trademarks of Apple Inc., registered in the U.S. and other countries and regions." / "Google, Gemini and
  Gemma are trademarks of Google LLC. OpenAI, ChatGPT and Codex are trademarks of OpenAI. Claude and Claude Code are
  trademarks of Anthropic, PBC. Meta and Llama are trademarks of Meta Platforms, Inc. NVIDIA and Nemotron are
  trademarks of NVIDIA Corporation. Qwen is a trademark of Alibaba Group. Mistral AI is a trademark of Mistral AI SAS.
  DeepSeek is a trademark of DeepSeek. Hugging Face is a trademark of Hugging Face, Inc." / "All other product names,
  logos and brands are the property of their respective owners." / "Roci is an independent app. It is not affiliated
  with, sponsored by or endorsed by any of these companies. Their names and logos are used only to identify their
  products and services, and Roci claims no ownership of them."
- Acknowledgements page: trademarks, then groups (title, description footer, rows name + licence → detail: copyright
  /notice, section "Licence" with full text (MIT, Apache-2.0, BSD-3-Clause, ISC in `config/licenses/`) or the name,
  accent "Open Website"). The Mac app needs its own list (its Swift packages, Rust crates, models); old groups'
  footers: "Parts of Roci's code come from these open-source apps, used under their licences." / "Interface …" etc.
  Source of truth: `THIRD_PARTY_NOTICES.md` and the package manifests.
- Version: `AppIdentity.version`. Copyright: add `NSHumanReadableCopyright` from the identity source.
