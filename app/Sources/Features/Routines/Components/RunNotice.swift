import Client
import SwiftUI
import UI

/// Why a run ended early, over its result's composer, with Try Again; nothing for one that finished.
struct RunNotice: View {
    let run: RoutineRun
    let onRetry: () -> Void

    var body: some View {
        switch run.status {
        case .failed:
            Notice(
                RoutinesCopy.failedTitle, message: run.error?.text, systemImage: "exclamationmark.triangle",
                tone: .failure, action: PageAction(SharedCopy.tryAgain, action: onRetry))
        case .stopped:
            Notice(
                RoutinesCopy.stoppedTitle, systemImage: "stop.circle",
                action: PageAction(SharedCopy.tryAgain, action: onRetry))
        case .queued, .running, .done: EmptyView()
        }
    }
}
