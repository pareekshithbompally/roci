import SwiftUI

/// The first page's words: the mark, one headline and one quiet line, centred. Its page wears `welcomeGround`.
public struct WelcomeHeader: View {
    private let title: String
    private let detail: String

    public init(_ title: String, detail: String) {
        self.title = title
        self.detail = detail
    }

    public var body: some View {
        VStack(spacing: Spacing.xLarge) {
            AppMark(size: IconSize.hero)
            VStack(spacing: Spacing.medium) {
                Text(title).font(Typography.title1).foregroundStyle(Palette.primaryText)
                    .accessibilityAddTraits(.isHeader)
                Text(detail).font(Typography.body).foregroundStyle(Palette.secondaryText)
            }
        }
        .multilineTextAlignment(.center)
        .frame(maxWidth: .infinity)
    }
}

extension View {
    /// A page's ground, with the app's colours from its top edge while it welcomes.
    public func welcomeGround(isWelcoming: Bool = true) -> some View {
        background(alignment: .top) {
            if isWelcoming { ColorSweep(height: Layout.welcomeSweep).transition(.opacity) }
        }
        .background(Palette.page)
    }
}

#Preview("Welcome header") {
    WelcomeHeader("Welcome", detail: "What the app does, in one line.")
        .frame(width: Layout.onboardingWidth, height: Layout.onboardingHeight)
        .welcomeGround()
}
