import SwiftUI

/// A form sheet's field under its name, for one too tall or wide for a settings row, with an optional line under it.
public struct SheetField<Field: View>: View {
    private let title: String
    private let footnote: String?
    private let field: Field

    public init(_ title: String, footnote: String? = nil, @ViewBuilder field: () -> Field) {
        self.title = title
        self.footnote = footnote
        self.field = field()
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: Spacing.compact) {
            Text(title).font(Typography.callout).foregroundStyle(Palette.secondaryText)
                .accessibilityHidden(true)
            field.accessibilityLabel(title)
            if let footnote {
                Text(footnote).font(Typography.callout).foregroundStyle(Palette.secondaryText)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
    }
}

#Preview("Sheet field", traits: .fixedLayout(width: Layout.sheetWidth, height: Layout.previewShort)) {
    SheetField("When to use it", footnote: "Leave empty to use it only with @ or /.") {
        TextField("What it does", text: .constant("")).textFieldStyle(.roundedBorder)
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
