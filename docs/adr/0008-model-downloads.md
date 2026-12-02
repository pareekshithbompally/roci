# 0008. Model downloads use reqwest in core

Status: accepted, 2026-12-02

## Context
Model files (up to several GB) were downloaded through a Swift background URLSession (`RociDownloads.swift`), called from Rust over C callbacks. That needs the Mac app, so the CLI couldn't download.

## Decision
`core::models` downloads with reqwest: resumable with HTTP ranges, checked against the catalog's SHA-256, with progress as `Event::ModelDownloadProgressed`. `RociDownloads.swift` and `models/transfer.rs` are deleted.

## Consequences
A download stops when the app quits and resumes on the next start, instead of continuing in the background. Revisit for iOS.
