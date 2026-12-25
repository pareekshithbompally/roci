import Client
import Foundation

/// What a proposed change to a card is called: beside its name, on its button, and once answered.
struct EntityChangeWords {
    let title: String
    let confirm: String
    let done: String
    let declined: String

    static let notChanged = String(localized: "Not changed")

    init(_ change: EntityChange) {
        switch change.action {
        case .create:
            (title, confirm) = (String(localized: "New card"), String(localized: "Add Card"))
            (done, declined) = (String(localized: "Added to People"), String(localized: "Not added"))
        case .delete:
            (title, confirm) = (String(localized: "Remove from People"), String(localized: "Remove"))
            (done, declined) = (String(localized: "Removed from People"), String(localized: "Kept"))
        case .update where change.heard != nil:
            (title, confirm) = (String(localized: "Link a name"), String(localized: "Link"))
            (done, declined) = (String(localized: "Linked"), String(localized: "Not linked"))
        case .update where change.combined != nil:
            (title, confirm) = (String(localized: "Combine"), String(localized: "Combine"))
            (done, declined) = (String(localized: "Combined"), String(localized: "Not combined"))
        case .update:
            (title, confirm) = (String(localized: "Change card"), String(localized: "Change Card"))
            (done, declined) = (String(localized: "Changed"), Self.notChanged)
        }
    }
}
