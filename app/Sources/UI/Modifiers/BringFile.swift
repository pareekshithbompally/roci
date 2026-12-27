import SwiftUI

extension EnvironmentValues {
    /// Copies a kept file to this device before it is shown; does nothing where every file is here already.
    @Entry public var bringFile: @Sendable (URL) async -> Void = { _ in }
}
