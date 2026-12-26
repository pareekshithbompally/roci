#if os(macOS)
    import Bindings
    import Client

    extension PlatformError {
        /// Runs a platform call, turning its failure into the backend's `PlatformError`.
        static func bridging<T>(_ call: () throws -> T) throws -> T {
            do {
                return try call()
            } catch let failure as PlatformFailure {
                switch failure {
                case .unavailable(let message): throw PlatformError.Unavailable(message: message)
                case .failed(let message): throw PlatformError.Failed(message: message)
                }
            } catch {
                throw PlatformError.Failed(message: String(describing: error))
            }
        }
    }
#endif
