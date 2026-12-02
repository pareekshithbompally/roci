# 0008. Model downloads use reqwest in core

Status: accepted, 2026-12-02

## Context
Model files (up to several GB) were downloaded through a Swift background URLSession (`RociDownloads.swift`), called from Rust over C callbacks. That needs the Mac app, so the CLI couldn't download.

## Decision
`core::models` downloads with reqwest. `RociDownloads.swift` and `models/transfer.rs` are deleted.
- **Resume:** a download writes to a partial file. A new attempt reads its length and asks for the rest with an HTTP `Range: bytes=<len>-` header, appending to it. If the server answers 200 instead of 206, the partial file is discarded and the download starts over.
- **Checksum:** every completed file is checked against the catalog's SHA-256 before it is moved into place and used. A mismatch deletes the file and fails with a checksum error; nothing uses an unchecked file.
- A 416 to a Range request means the partial file is already whole: it goes straight to the checksum check.
- Progress is reported as `Event::ModelDownloadProgressed`.
- Tests cover resuming from a partial file against a local test server, the 200-instead-of-206 fallback, and the checksum failure.

## Consequences
A download stops when the app quits and resumes on the next start, instead of continuing in the background. Revisit for iOS.
