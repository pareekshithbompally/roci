#if os(macOS)
    import Client
    import SwiftUI
    import UI

    /// Settings › Storage: Location, How Long to Keep, Space, Search Index, Model Catalog.
    struct StorageSettingsView: View {
        @Bindable var model: StorageViewModel
        let header: PaneHeader
        @State private var confirming: Confirmation?

        /// A destructive step waiting for its confirm.
        private enum Confirmation: Identifiable {
            case shorten(RetentionClass, days: Int)
            case deleteAll(RetentionClass)
            case clearCache
            case rebuild

            var id: String {
                switch self {
                case .shorten(let c, let days): "shorten-\(c)-\(days)"
                case .deleteAll(let c): "delete-\(c)"
                case .clearCache: "cache"
                case .rebuild: "rebuild"
                }
            }
        }

        var body: some View {
            SettingsPage(header: header, failure: model.saving.failure, isLoading: !model.saving.isLoaded) {
                SettingsSection(String(localized: "Location")) {
                    SettingsRow(model.settings.dataFolder, glyph: .symbol("folder")) {
                        CopyButton(model.settings.dataFolder, help: String(localized: "Copy path"))
                        IconButton("arrow.up.forward.app", help: ShowInFinderAction.title) {
                            model.revealDataFolder()
                        }
                    }
                    .lineLimit(1)
                    .truncationMode(.middle)
                }
                SettingsSection(
                    String(localized: "How Long to Keep"),
                    footer: String(
                        localized:
                            "Older items are removed automatically. Meetings still recording or transcribing are never removed."
                    )
                ) {
                    ForEach(model.settings.retention) { row in
                        SettingsRow(StorageWords.label(row.retentionClass), detail: StorageWords.contents(row)) {
                            retentionMenu(row)
                        }
                    }
                }
                SettingsSection(String(localized: "Space")) {
                    SettingsRow(String(localized: "Database")) { size(model.settings.databaseBytes) }
                    SettingsRow(
                        String(localized: "Cache"),
                        detail: String(localized: "Temporary audio and downloaded data; rebuilt when needed.")
                    ) {
                        size(model.settings.cacheBytes)
                        Button(String(localized: "Clear Cache")) { confirming = .clearCache }
                            .disabled(model.settings.cacheBytes == 0)
                    }
                    SettingsRow(String(localized: "Downloaded Models")) { size(model.settings.modelsBytes) }
                    SettingsRow(String(localized: "Total")) {
                        SettingsValue(model.settings.totalBytes.formatted(.byteCount(style: .file)), emphasized: true)
                    }
                }
                SettingsSection(
                    String(localized: "Search Index"),
                    footer: String(localized: "Rebuild All wipes and re-indexes every meeting and chat.")
                ) {
                    ForEach(model.settings.index) { row in indexRow(row) }
                    SettingsAction(
                        String(localized: "Rebuild All"), isBusy: model.indexing == .all,
                        busyTitle: String(localized: "Rebuilding…")
                    ) { confirming = .rebuild }
                    .disabled(model.indexing != nil && model.indexing != .all)
                }
                SettingsSection(
                    String(localized: "Model Catalog"),
                    footer: catalogFooter
                ) {
                    SettingsRow("models.dev") {
                        if model.refreshingCatalog { ProgressView().controlSize(.small) }
                        Button(String(localized: "Refresh Catalog")) { Task { await model.refreshCatalog() } }
                            .disabled(model.refreshingCatalog)
                    }
                }
            }
            .confirmationDialog(
                confirmTitle, isPresented: Binding(get: { confirming != nil }, set: { if !$0 { confirming = nil } }),
                titleVisibility: .visible, presenting: confirming
            ) { pending in
                Button(confirmAction(pending), role: .destructive) { Task { await run(pending) } }
            } message: { pending in
                Text(confirmMessage(pending))
            }
            .task { await model.load() }
        }

        // MARK: Rows

        private func retentionMenu(_ row: RetentionRow) -> some View {
            Menu(StorageWords.period(row.days)) {
                ForEach(model.settings.retentionDaysOptions, id: \.self) { days in
                    Button(StorageWords.period(days)) { choose(days, for: row) }
                }
                Button(StorageWords.period(nil)) { choose(nil, for: row) }
                Divider()
                Button(String(localized: "Delete All…"), role: .destructive) {
                    confirming = .deleteAll(row.retentionClass)
                }
            }
            .settingsMenu()
            .accessibilityLabel(String(localized: "Keep \(StorageWords.label(row.retentionClass).lowercased())"))
        }

        /// A shorter period removes items now: it confirms first.
        private func choose(_ days: Int?, for row: RetentionRow) {
            if let days, row.shorterDays.contains(days) {
                confirming = .shorten(row.retentionClass, days: days)
            } else {
                Task { await model.setRetention(row.retentionClass, days: days) }
            }
        }

        private func indexRow(_ row: IndexRow) -> some View {
            let scope: StorageViewModel.Indexing = row.meetings ? .meetings : .chats
            let detail =
                row.meetings
                ? String(localized: "\(row.indexed) of \(row.total) indexed · \(row.pieces) transcript pieces")
                : String(localized: "\(row.indexed) of \(row.total) indexed · \(row.pieces) chat pieces")
            return SettingsRow(
                row.meetings ? String(localized: "Meetings") : String(localized: "Chats"), detail: detail
            ) {
                StatusBadge(
                    row.synced ? String(localized: "Synced") : String(localized: "Stale"),
                    tone: row.synced ? .success : .warning)
                Button(
                    model.indexing == scope
                        ? String(localized: "Indexing…")
                        : row.meetings ? String(localized: "Re-index Meetings") : String(localized: "Re-index Chats")
                ) { Task { await model.reindex(scope) } }
                .disabled(model.indexing != nil)
            }
        }

        private func size(_ bytes: Int) -> some View {
            SettingsValue(bytes.formatted(.byteCount(style: .file)))
        }

        private var catalogFooter: String {
            let base = String(localized: "Model abilities, context sizes and prices come from models.dev.")
            return switch model.catalogRefreshed {
            case true?: base + " " + String(localized: "Model catalog updated")
            case false?: base + " " + String(localized: "Couldn’t reach models.dev")
            case nil: base
            }
        }

        // MARK: Confirms

        private var confirmTitle: String { confirming.map(title) ?? "" }

        private func title(_ pending: Confirmation) -> String {
            switch pending {
            case .shorten(let c, let days):
                String(
                    localized: "Delete \(StorageWords.label(c).lowercased()) older than \(StorageWords.period(days))?")
            case .deleteAll(let c): String(localized: "Delete all \(StorageWords.label(c).lowercased())?")
            case .clearCache: String(localized: "Clear the cache?")
            case .rebuild: String(localized: "Rebuild the search index?")
            }
        }

        private func confirmMessage(_ pending: Confirmation) -> String {
            switch pending {
            case .shorten:
                String(
                    localized:
                        "Older ones are removed now, and from now on as they reach that age. This can’t be undone.")
            case .deleteAll(let c): String(localized: "This removes \(StorageWords.deletes(c)). It can’t be undone.")
            case .clearCache: String(localized: "Temporary files are removed and fetched again when needed.")
            case .rebuild: String(localized: "Clears and re-indexes every meeting and chat. This can take a while.")
            }
        }

        private func confirmAction(_ pending: Confirmation) -> String {
            if case .rebuild = pending { return String(localized: "Rebuild") }
            return String(localized: "Delete")
        }

        private func run(_ pending: Confirmation) async {
            switch pending {
            case .shorten(let c, let days): await model.setRetention(c, days: days)
            case .deleteAll(let c): await model.deleteAll(c)
            case .clearCache: await model.clearCache()
            case .rebuild: await model.reindex(.all)
            }
        }
    }

    /// The words of Storage's classes and periods (Rust sends the classes and days).
    enum StorageWords {
        static func label(_ c: RetentionClass) -> String {
            switch c {
            case .meetings: String(localized: "Meetings")
            case .recordings: String(localized: "Recordings")
            case .chats: String(localized: "Chats")
            case .images: String(localized: "Images")
            case .dictations: String(localized: "Dictations")
            }
        }

        static func period(_ days: Int?) -> String {
            days.map { String(localized: "\($0) days") } ?? String(localized: "Forever")
        }

        /// "12 meetings", "31 recordings · 82.4 MB".
        static func contents(_ row: RetentionRow) -> String {
            let count: String =
                switch row.retentionClass {
                case .meetings:
                    row.count == 1 ? String(localized: "1 meeting") : String(localized: "\(row.count) meetings")
                case .recordings:
                    row.count == 1 ? String(localized: "1 recording") : String(localized: "\(row.count) recordings")
                case .chats: row.count == 1 ? String(localized: "1 chat") : String(localized: "\(row.count) chats")
                case .images: row.count == 1 ? String(localized: "1 image") : String(localized: "\(row.count) images")
                case .dictations:
                    row.count == 1 ? String(localized: "1 dictation") : String(localized: "\(row.count) dictations")
                }
            guard let bytes = row.bytes, row.count > 0 else { return count }
            return count + " · " + bytes.formatted(.byteCount(style: .file))
        }

        /// What Delete All removes.
        static func deletes(_ c: RetentionClass) -> String {
            switch c {
            case .meetings:
                String(localized: "every meeting with its transcript, summary, notes, to-dos and audio")
            case .recordings: String(localized: "the audio of every meeting; the meetings and their transcripts stay")
            case .chats: String(localized: "every chat with its images, speech and attachments")
            case .images: String(localized: "every image made in chat; the chats stay")
            case .dictations: String(localized: "every dictation")
            }
        }
    }
#endif
