#if os(macOS)
    import Bindings
    import Client
    import Foundation

    /// `NotesStore` as the backend's `NotesStore` callback (ADR 0020).
    final class NotesStoreAdapter: Bindings.NotesStore {
        private let store: any NotesStore

        init(_ store: any NotesStore) {
            self.store = store
        }

        func requestAccess() throws -> Bool {
            let store = store
            return try call { try BlockingCall.run { await store.requestAccess() } }
        }

        func listNotes() throws -> [Bindings.AppleNote] {
            try call { try store.notes().map(\.bindings) }
        }

        func readNote(id: String) throws -> Bindings.AppleNote? {
            try call { try store.note(id: id)?.bindings }
        }

        func readBody(id: String) throws -> String? {
            try call { try store.body(id: id) }
        }

        func createNote(folder: String, html: String) throws -> String {
            try call { try store.create(in: folder, html: html) }
        }

        func replaceNote(id: String, html: String) throws {
            try call { try store.replace(id: id, html: html) }
        }

        func showNote(id: String) throws {
            try call { try store.show(id: id) }
        }

        func wordNote(meetingId: String, createdAt: Int64) -> Bindings.NoteWording {
            store.wording(meetingId: meetingId, createdAt: Date(unixMs: createdAt)).bindings
        }

        private func call<T>(_ work: () throws -> T) throws -> T {
            if CallbackThread.assertOffMain() != nil {
                throw PlatformError.Failed(message: "called on the main thread")
            }
            return try PlatformError.bridging(work)
        }
    }
#endif
