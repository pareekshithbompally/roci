#if os(iOS)
    import SwiftUI

    extension View {
        /// How every iPhone list and form stands: the system's inset cards, one even gap between them, and the first close
        /// under the title, where the system leaves a band of its own.
        public func groupedCards() -> some View {
            listStyle(.insetGrouped)
                .listSectionSpacing(Spacing.large)
                .contentMargins(.top, Spacing.small, for: .scrollContent)
        }
    }

    #Preview("Grouped cards") {
        List {
            Section { Text("Dictations") }
            Section("Today") { Text("Launch checklist") }
        }
        .groupedCards()
    }
#endif
