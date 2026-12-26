#if os(iOS)
    import PhotosUI
    import SwiftUI
    import UniformTypeIdentifiers

    /// Photos and files picked on the iPhone, copied to a place the app can read until they are sent.
    enum PickedFiles {
        /// Files from the Files app, which are only readable for a moment.
        static func copy(_ urls: [URL]) -> [URL] {
            urls.compactMap { url in
                let isScoped = url.startAccessingSecurityScopedResource()
                defer { if isScoped { url.stopAccessingSecurityScopedResource() } }
                guard let place = try? makePlace(url.lastPathComponent) else { return nil }
                return (try? FileManager.default.copyItem(at: url, to: place)) == nil ? nil : place
            }
        }

        /// Photos, as JPEG: what every model that sees pictures takes.
        static func save(_ photos: [PhotosPickerItem]) async -> [URL] {
            var saved: [URL] = []
            for (index, photo) in photos.enumerated() {
                guard let data = try? await photo.loadTransferable(type: Data.self),
                    let jpeg = UIImage(data: data)?.jpegData(compressionQuality: quality),
                    let place = try? makePlace("Photo \(index + 1).jpg"), (try? jpeg.write(to: place)) != nil
                else { continue }
                saved.append(place)
            }
            return saved
        }

        private static let quality = 0.85

        private static func makePlace(_ name: String) throws -> URL {
            let folder = URL.temporaryDirectory.appending(path: UUID().uuidString, directoryHint: .isDirectory)
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            return folder.appending(path: name)
        }
    }
#endif
