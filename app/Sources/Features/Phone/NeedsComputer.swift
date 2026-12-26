#if os(iOS)
    import SwiftUI
    import UI

    /// What only the Mac has or does, while it is away.
    struct NeedsComputer: View {
        let title: String
        var message = PhoneCopy.opensLater

        var body: some View {
            EmptyState(title, glyph: .connection(isConnected: false), message: message)
        }
    }

    /// What stands in place of a search's hits: loading, no match, the Mac away, or a failure to try again.
    struct SearchNote: View {
        /// Nil until something is searched for.
        let phase: ListPhase?
        let isAway: Bool
        let noMatch: String
        let onTryAgain: () async -> Void

        var body: some View {
            switch phase {
            case .firstLoad where !isAway: ProgressView()
            case .noMatch: EmptyState(noMatch, systemImage: "magnifyingglass")
            case let phase? where phase.lacksHits(isAway: isAway):
                if isAway {
                    NeedsComputer(title: PhoneCopy.searchNeedsMac, message: PhoneCopy.searchesLater)
                } else {
                    EmptyState(
                        SharedCopy.searchFailed, systemImage: "exclamationmark.triangle",
                        action: PageAction(SharedCopy.tryAgain) { Task { await onTryAgain() } })
                }
            default: EmptyView()
            }
        }
    }

    extension ListPhase {
        /// The rows held are an older search's: the one asked for couldn't be run.
        func lacksHits(isAway: Bool) -> Bool {
            switch self {
            case .failed: true
            case .firstLoad: isAway
            default: false
            }
        }
    }
#endif
