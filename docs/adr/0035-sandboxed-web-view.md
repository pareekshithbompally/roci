# 0035. One sandboxed web view, for an artifact's page only

Status: accepted, 2026-12-21.

## Context
The app has no web views (conventions, I4). The owner gave the rule's reason on 2026-12-21, recorded here for the first time: a chat drawn in a web view is held to 60 Hz, and the chat must scroll at the display's rate. An artifact (ADR 0034) is a live web page, which only a web engine can run. It is a content pane beside a native chat, not the chat, so the reason for the rule does not reach it.

## Decision
- The kit has one web view, `SandboxedWebView`, on SwiftUI's `WebView` and `WebPage` (macOS 26). Nothing else in the app may use WebKit, and it shows one thing: an artifact's page.
- **The chat, replies, notes and every other screen stay native.** Math and Mermaid in replies are unchanged (ADR 0024), and MCP Apps stay deferred (ADR 0005).
- **No network.** The page and the files beside it are served by the app under a private scheme, each with a content security policy that allows scripts and styles from the page and that scheme only, pictures and sound only as data, and no requests, frames or form posts at all.
- **Nothing leaves by navigating.** Only the private scheme may load. A web link is shown to the person first and opens in the default browser only on their yes, since a page can click its own links; any other navigation is cancelled.
- **Sensors and peers.** Camera, microphone and motion are refused. Peer connections answer to no policy, so each page starts without them. Known limit: WebKit has no switch for them, and a page set on it can still reach one through an empty frame, or ask the system to look up a host name; neither can read anything outside the page.
- **No stored data.** The page's data store is not persistent, and each load is a fresh page.
- **No bridge.** The page has no message handler and no way to call into the app. The app never reads from the page.
- **Only bundled files load beside the page**, by name, from `core::library::artifacts::runtime` (ADR 0034).
- The page runs in WebKit's own process. A failed load or an ended process shows `FailureNote` with Reload, and Reload is always in the artifact's menu, so a page that hangs can be loaded afresh while the app stays responsive.

## Consequences
- A page cannot fetch data, load a web image or a CDN script, or send anything out. Pages that need those do not work, by design.
- The rule in the conventions and in CLAUDE.md I4 now names this one exception.
- The sandbox is proved by a test page that tries all three ways out; it is part of the phase's proof, not of the unit tests.
