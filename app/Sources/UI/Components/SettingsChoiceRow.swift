import SwiftUI

/// A settings row chosen by pressing it, a check on the chosen one; `leading` holds a control that acts without choosing.
public struct SettingsChoiceRow<Leading: View>: View {
    private let title: String
    private let detail: String?
    private let failure: String?
    private let isChosen: Bool
    private let choose: () -> Void
    private let leading: Leading

    /// `failure`: what went wrong with this row, in place of its detail.
    public init(
        _ title: String, detail: String? = nil, failure: String? = nil, isChosen: Bool, choose: @escaping () -> Void,
        @ViewBuilder leading: () -> Leading
    ) {
        self.title = title
        self.detail = detail
        self.failure = failure
        self.isChosen = isChosen
        self.choose = choose
        self.leading = leading()
    }

    public var body: some View {
        HStack(spacing: .zero) {
            leading.padding(.leading, Spacing.small)
            Button(action: choose) {
                SettingsRow(title, detail: detail, failure: failure) {
                    // Hidden, not absent, so choosing moves nothing.
                    Image(systemName: "checkmark")
                        .font(Typography.body.weight(SymbolWeight.control))
                        .foregroundStyle(Palette.accent)
                        .opacity(isChosen ? 1 : 0)
                        .accessibilityHidden(true)
                }
                .contentShape(.rect)
            }
            .buttonStyle(.plain)
            .accessibilityAddTraits(isChosen ? .isSelected : [])
        }
    }
}

#Preview("Settings choice rows") {
    SettingsSection("Voices") {
        SettingsChoiceRow("Eve", detail: "English", isChosen: true, choose: {}) {
            IconButton("play.fill", help: "Play Eve", tone: .accent) {}
        }
        SettingsChoiceRow("Ara", isChosen: false, choose: {}) {
            IconButton("stop.fill", help: "Stop Ara", tone: .accent) {}
        }
        SettingsChoiceRow("Leo", failure: "Your key’s limit is reached.", isChosen: false, choose: {}) {
            IconButton("play.fill", help: "Play Leo", tone: .accent) {}
        }
    }
    .frame(width: Layout.settingsColumn)
    .padding(Spacing.large)
    .background(Palette.page)
}
