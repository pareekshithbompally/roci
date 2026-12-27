#if os(iOS)
    import SwiftUI

    /// One plain line under a page's title about how the connection stands, and what helps: no box, as Mail does it.
    public struct StatusLine: View {
        private let title: String
        private let isConnected: Bool
        private let action: PageAction?

        public init(_ title: String, isConnected: Bool, action: PageAction? = nil) {
            self.title = title
            self.isConnected = isConnected
            self.action = action
        }

        public var body: some View {
            HStack(spacing: Spacing.compact) {
                ConnectionMark(size: IconSize.small, isConnected: isConnected)
                Text(title).foregroundStyle(Palette.secondaryText)
                Spacer(minLength: Spacing.small)
                if let action {
                    Button(action: action.action) {
                        Text(action.title)
                            .font(Typography.callout.weight(Typography.strongWeight))
                            .foregroundStyle(Palette.primaryText)
                            .frame(minHeight: Control.small)
                            .touchTarget()
                    }
                    .buttonStyle(.plain)
                }
            }
            .font(Typography.callout)
            .frame(minHeight: Control.small)
            .padding(.horizontal, Spacing.roomy)
            .accessibilityElement(children: .contain)
        }
    }

    #Preview("Status lines") {
        VStack(spacing: Spacing.large) {
            StatusLine("Can’t reach Studio Mac", isConnected: false, action: PageAction("Try Again") {})
            StatusLine("Connecting…", isConnected: false)
            StatusLine("Connected", isConnected: true)
        }
        .padding(.vertical, Spacing.large)
        .background(Palette.page)
    }
#endif
