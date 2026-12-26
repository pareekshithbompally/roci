import SwiftUI

/// What to do, in order: each step numbered, with a quiet line under it where it needs one.
public struct NumberedSteps: View {
    public struct Step: Sendable {
        public let title: String
        public let detail: String?

        public init(_ title: String, detail: String? = nil) {
            self.title = title
            self.detail = detail
        }
    }

    private let steps: [Step]

    public init(_ steps: [Step]) {
        self.steps = steps
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: Spacing.medium) {
            ForEach(Array(steps.enumerated()), id: \.offset) { index, step in
                Label {
                    VStack(alignment: .leading, spacing: Spacing.hairline) {
                        Text(step.title).font(Typography.body).foregroundStyle(Palette.primaryText)
                        if let detail = step.detail {
                            Text(detail).font(Typography.callout).foregroundStyle(Palette.secondaryText)
                        }
                    }
                } icon: {
                    Image(systemName: "\(index + 1).circle.fill").foregroundStyle(Palette.primaryText)
                }
            }
        }
        .multilineTextAlignment(.leading)
    }
}

#Preview("Numbered steps") {
    NumberedSteps([.init("Open Settings"), .init("Turn on Sync", detail: "On both devices")])
        .padding(Spacing.large)
        .background(Palette.page)
}
