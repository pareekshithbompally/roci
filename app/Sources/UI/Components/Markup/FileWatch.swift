#if os(macOS)
    import Foundation

    /// Says when another app writes a file (macOS tells its presenters); our own saves are told apart by its stamp.
    @MainActor final class FileWatch {
        private struct Stamp: Equatable {
            let id: Int?
            let size: Int?
            let modified: Date?

            init(_ url: URL) {
                let facts = try? FileManager.default.attributesOfItem(atPath: url.path)
                id = facts?[.systemFileNumber] as? Int
                size = facts?[.size] as? Int
                modified = facts?[.modificationDate] as? Date
            }
        }

        private let url: URL
        private var known: Stamp
        private var isPaused = false
        private let presenter: Presenter
        private let onChange: @MainActor () -> Void

        init(_ url: URL, onChange: @escaping @MainActor () -> Void) {
            self.url = url
            self.onChange = onChange
            known = Stamp(url)
            presenter = Presenter(url)
            presenter.onChange = { [weak self] in Task { @MainActor in self?.check() } }
            // macOS holds a presenter until it is removed: `stop`.
            NSFileCoordinator.addFilePresenter(presenter)
        }

        /// While we write the file ourselves.
        func pause() { isPaused = true }

        func resume() {
            known = Stamp(url)
            isPaused = false
        }

        func stop() { NSFileCoordinator.removeFilePresenter(presenter) }

        private func check() {
            let now = Stamp(url)
            guard !isPaused, now != known, now.id != nil else { return }
            known = now
            onChange()
        }
    }

    private final class Presenter: NSObject, NSFilePresenter, @unchecked Sendable {
        let presentedItemURL: URL?
        let presentedItemOperationQueue = OperationQueue.main
        /// Set once, before macOS knows the presenter.
        var onChange: @Sendable () -> Void = {}

        init(_ url: URL) { presentedItemURL = url }

        func presentedItemDidChange() { onChange() }
    }
#endif
