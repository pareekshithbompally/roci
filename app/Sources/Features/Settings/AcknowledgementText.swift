import SwiftUI
import UI

/// One project's credit and its licence in full, the same in both apps.
struct AcknowledgementText: View {
    static let openWebsite = String(localized: "Open Website")

    let item: Acknowledgements.Item

    var body: some View {
        VStack(alignment: .leading, spacing: Spacing.large) {
            if let credit = item.credit { SettingsProse(paragraphs: [credit]) }
            SettingsProse(
                item.license,
                paragraphs: [item.licenseText ?? String(localized: "The full licence is on its website.")])
        }
    }
}
