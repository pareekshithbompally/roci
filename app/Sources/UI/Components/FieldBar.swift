#if os(iOS)
    import SwiftUI

    /// A page's bottom bar: a field and one round button, in one place and one size on every page that has it.
    struct FieldBar<Field: View, Action: View>: View {
        @ViewBuilder let field: Field
        @ViewBuilder let action: Action

        var body: some View {
            HStack(spacing: Spacing.medium) {
                field
                action
            }
            .padding(.horizontal, Spacing.xLarge)
            .padding(.vertical, Spacing.small)
        }
    }

    /// The bar's field: a glass capsule as tall as the button beside it.
    struct BarField: ViewModifier {
        @ScaledSize(limit: Layout.controlGrowth) private var height = Control.bar

        func body(content: Content) -> some View {
            content
                .padding(.horizontal, Spacing.roomy)
                .frame(maxWidth: .infinity, minHeight: height, alignment: .leading)
                .glassEffect(.regular.interactive(), in: .capsule)
                .contentShape(.capsule)
        }
    }
#endif
