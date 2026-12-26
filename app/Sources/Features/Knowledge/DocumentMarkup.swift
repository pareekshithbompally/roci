#if os(macOS)
    import Client
    import Foundation
    import Observation
    import UI

    /// A PDF open in Knowledge: its marks saved into the file through Rust, its look kept for the next PDF.
    @Observable @MainActor
    final class DocumentMarkup {
        @ObservationIgnored private(set) var pdf: PDFMarkup
        /// Its page is up; once it isn't, this goes when nothing is left to save.
        @ObservationIgnored var isShown = true
        private let saving: PendingSave

        init(path: String, look: MarkupLook, client: any BackendClient) {
            let saving = PendingSave(after: Motion.markupSaveDebounce, failureNote: KnowledgeCopy.markupNotSaved)
            self.saving = saving
            let pdf = PDFMarkup(
                url: client.fileURL(path: path), look: look, onChange: { [weak saving] in saving?.schedule() },
                onLook: { look in Task { try? await client.saveMarkupStyle(MarkupStyle(look)) } },
                scan: { page in
                    // A page that can't be read shows without a highlight.
                    let words = try? await client.readPageWords(path: path, page: page)
                    return (words ?? []).map { ScannedWord(text: $0.text, line: $0.line, box: $0.box) }
                })
            self.pdf = pdf
            saving.write = { [weak pdf] in
                guard let pdf, pdf.hasUnsaved, pdf.isAtRest else { return }
                try await Self.save(pdf, path: path, client: client)
            }
        }

        /// Why the last save failed, until one succeeds.
        var failure: String? { saving.failure }

        /// Writes the file beside itself, then has Rust swap it in, so the file is never half written.
        private static func save(_ pdf: PDFMarkup, path: String, client: any BackendClient) async throws {
            let draft = try await client.makeDraftPath(path: path)
            try pdf.write(to: draft)
            do {
                try await client.commitMarkup(path: path)
                pdf.drafted()
            } catch {
                pdf.discard(draft)
                throw error
            }
        }

        /// Saves what is finished; a text box still being written waits.
        func save() async { await saving.flush() }

        /// Ends what is being written, then saves it all.
        func finish() async {
            pdf.finishEditing()
            await saving.flush()
        }

        /// The file is about to be deleted.
        func discard() async { await saving.cancel() }
    }

    extension MarkupLook {
        init(_ style: MarkupStyle) {
            self.init(
                highlight: HighlightMark(rawValue: style.textMark.rawValue) ?? .yellow,
                border: style.border.flatMap { MarkupInk(rawValue: $0.rawValue) },
                fill: style.fill.flatMap { MarkupInk(rawValue: $0.rawValue) }, lineWidth: style.lineWidth,
                textSize: style.textSize)
        }
    }

    extension MarkupStyle {
        init(_ look: MarkupLook) {
            self.init(
                textMark: TextMark(rawValue: look.highlight.rawValue) ?? .yellow,
                border: look.border.flatMap { InkColor(rawValue: $0.rawValue) },
                fill: look.fill.flatMap { InkColor(rawValue: $0.rawValue) }, lineWidth: look.lineWidth,
                textSize: look.textSize)
        }
    }
#endif
