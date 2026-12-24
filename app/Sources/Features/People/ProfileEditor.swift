import Client
import Foundation
import Observation
import SwiftUI
import UI

/// Edits one card in place: its fields as typed, and what came of saving them.
@Observable @MainActor
public final class ProfileEditor {
    /// Nil while the card is only read.
    var draft: EntityProfile?
    /// Others who go by one of the names typed: asked whether they are the same.
    var known: [Entity] = []
    private(set) var isSaving = false
    private(set) var failure: String?
    private var id: String?
    private var entityType = PeopleShow.person.rawValue
    private var isSelf = false
    private let client: any BackendClient

    init(client: any BackendClient) { self.client = client }

    var isEditing: Bool { draft != nil }
    /// Nothing was typed yet.
    var isBlank: Bool { draft == EntityProfile() }

    func begin(_ detail: EntityDetail, isSelf: Bool) {
        (id, entityType, self.isSelf) = (detail.entity.id, detail.entity.entityType, isSelf)
        (draft, failure) = (detail.profile, nil)
    }

    /// The user's own card, before there is one.
    func beginOwn() {
        (id, entityType, isSelf) = (nil, PeopleShow.person.rawValue, true)
        (draft, failure) = (EntityProfile(), nil)
    }

    func cancel() { (draft, failure, known) = (nil, nil, []) }

    /// `combine`: those already known by one of its names are the same one.
    func save(combine: Bool = false) async {
        guard let draft, !isSaving else { return }
        isSaving = true
        defer { isSaving = false }
        do {
            let edit = EntityEdit(id: id, entityType: entityType, profile: draft, isSelf: isSelf, combine: combine)
            switch try await client.saveEntity(edit) {
            case .saved: cancel()
            case .known(let others): known = others
            }
        } catch let error as ClientError where error.code == .invalidInput {
            failure = error.detail
        } catch {
            failure = PeopleCopy.actionFailed
        }
    }

    // MARK: The page's buttons

    private enum Action: String { case edit, cancel, done }

    /// Edit; while editing, Cancel (when there is a card to go back to) and Done.
    func actions(canCancel: Bool = true) -> [SurfaceAction] {
        guard let draft else {
            return [SurfaceAction(Action.edit.rawValue, title: PeopleCopy.edit)]
        }
        let isNamed = !draft.name.trimmingCharacters(in: .whitespaces).isEmpty
        let done = SurfaceAction(
            Action.done.rawValue, title: PeopleCopy.done, isEnabled: isNamed && !isSaving, role: .confirm,
            shortcut: KeyboardShortcut(.return, modifiers: .command))
        guard canCancel else { return [done] }
        return [SurfaceAction(Action.cancel.rawValue, title: PeopleCopy.cancel, shortcut: .cancelAction), done]
    }

    /// Whether `action` was one of its buttons.
    func perform(_ action: SurfaceAction.ID, on detail: EntityDetail?, isSelf: Bool) -> Bool {
        switch Action(rawValue: action) {
        case .edit: if let detail { begin(detail, isSelf: isSelf) }
        case .cancel: cancel()
        case .done: Task { await save() }
        case nil: return false
        }
        return true
    }
}
