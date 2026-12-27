import SwiftUI

/// Where one of the things to do stands.
public enum StepState: Hashable, Sendable {
    case waiting, working, done, failed
}

/// A step's own live mark: an empty ring, a spinner, a green tick, or a red exclamation mark.
struct StepMark: View {
    private let state: StepState

    init(_ state: StepState) { self.state = state }

    var body: some View {
        switch state {
        case .waiting: symbol("circle", tint: Palette.tertiaryText, label: String(localized: "Not done"))
        case .working: ProgressView()
        case .done: symbol("checkmark.circle.fill", tint: Palette.success, label: String(localized: "Done"))
        case .failed:
            symbol("exclamationmark.circle.fill", tint: Palette.failure, label: String(localized: "Didn’t work"))
        }
    }

    private func symbol(_ name: String, tint: Color, label: String) -> some View {
        Image(systemName: name).font(Typography.title3).foregroundStyle(tint).accessibilityLabel(label)
    }
}

#Preview("Step marks") {
    HStack(spacing: Spacing.large) {
        ForEach([StepState.waiting, .working, .done, .failed], id: \.self) { StepMark($0) }
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
