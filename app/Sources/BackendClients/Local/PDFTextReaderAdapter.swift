#if os(macOS)
    import Bindings
    import Client
    import Foundation

    /// `PDFTextReader` as the backend's `DocumentReader` callback (ADR 0020).
    final class PDFTextReaderAdapter: DocumentReader {
        private let reader: any PDFTextReader

        init(_ reader: any PDFTextReader) {
            self.reader = reader
        }

        func readPdfPages(path: String) throws -> [String] {
            if CallbackThread.assertOffMain() != nil {
                throw PlatformError.Failed(message: "called on the main thread")
            }
            return try PlatformError.bridging { try reader.pages(path: path) }
        }

        func readPdfNotes(path: String) throws -> [String] {
            if CallbackThread.assertOffMain() != nil {
                throw PlatformError.Failed(message: "called on the main thread")
            }
            return try PlatformError.bridging { try reader.notes(path: path) }
        }

        func readPageWords(path: String, page: UInt32) throws -> [Bindings.PageWord] {
            if CallbackThread.assertOffMain() != nil {
                throw PlatformError.Failed(message: "called on the main thread")
            }
            return try PlatformError.bridging { try reader.words(path: path, page: page).map(Bindings.PageWord.init) }
        }

        func readText(path: String) throws -> String {
            if CallbackThread.assertOffMain() != nil {
                throw PlatformError.Failed(message: "called on the main thread")
            }
            return try PlatformError.bridging { try reader.text(path: path) }
        }

        func readPicture(path: String, page: UInt32?, maxSide: UInt32) throws -> Data {
            if CallbackThread.assertOffMain() != nil {
                throw PlatformError.Failed(message: "called on the main thread")
            }
            return try PlatformError.bridging { try reader.picture(path: path, page: page, maxSide: maxSide) }
        }
    }
#endif
