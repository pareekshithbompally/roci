#if os(iOS)
    import SwiftUI

    /// An iPhone list's row: what it is, in two lines at most, and when, quiet at its end.
    public struct DatedRow: View {
        private let title: String
        private let when: String
        private static let lines = 2

        public init(_ title: String, when: String) {
            self.title = title
            self.when = when
        }

        public var body: some View {
            HStack(alignment: .firstTextBaseline, spacing: Spacing.small) {
                Text(title)
                    .font(Typography.body)
                    .foregroundStyle(Palette.primaryText)
                    .lineLimit(Self.lines)
                    .multilineTextAlignment(.leading)
                Spacer(minLength: Spacing.small)
                Text(when)
                    .font(Typography.callout)
                    .foregroundStyle(Palette.secondaryText)
                    .fixedSize()
            }
        }
    }

    #Preview("Dated row") {
        List {
            DatedRow("Launch checklist", when: "14:05")
            DatedRow(String(repeating: "Ask Priya about the beta invite before Friday. ", count: 4), when: "Yesterday")
        }
    }
#endif
