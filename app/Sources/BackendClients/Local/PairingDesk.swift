#if os(macOS)
    import Bindings
    import Client
    import Foundation

    /// The backend's listener for paired devices: open while a device is paired or a code is on screen.
    actor PairingDesk {
        private let backend: Backend
        private let network: any PairingNetwork
        private let urlScheme: String
        /// The listener, or its start under way, so two callers share one.
        private var opening: Task<PairingHost, any Error>?
        private var following: Task<Void, Never>?
        private var connected: Set<String> = []
        private var watchers: [UUID: AsyncStream<Set<String>>.Continuation] = [:]

        init(backend: Backend, network: any PairingNetwork, urlScheme: String) {
            self.backend = backend
            self.network = network
            self.urlScheme = urlScheme
        }

        /// Listens again after a launch when a device is paired.
        func resume() async throws {
            if try await !backend.listPairedDevices().isEmpty { _ = try await open() }
        }

        func makeInvite() async throws -> Bindings.PairingInvite {
            try await open().makeInvite(scheme: urlScheme)
        }

        func cancelInvite() async {
            try? await opening?.value.cancelInvite()
        }

        func remove(id: String) async throws {
            try await open().removeDevice(id: id)
        }

        /// Lets go of the listener, which closes every connection.
        func close() {
            following?.cancel()
            following = nil
            opening = nil
            announce([])
        }

        nonisolated func connectedDevices() -> AsyncStream<Set<String>> {
            let id = UUID()
            return AsyncStream(bufferingPolicy: .bufferingNewest(1)) { continuation in
                continuation.onTermination = { _ in Task { await self.unwatch(id) } }
                Task { await self.watch(id, continuation) }
            }
        }

        private func watch(_ id: UUID, _ continuation: AsyncStream<Set<String>>.Continuation) {
            watchers[id] = continuation
            continuation.yield(connected)
        }

        private func unwatch(_ id: UUID) { watchers[id] = nil }

        private func open() async throws -> PairingHost {
            if let opening { return try await opening.value }
            let task = Task { [backend, network] in
                try await backend.startPairingHost(network: PairingNetworkAdapter(network))
            }
            opening = task
            do {
                let host = try await task.value
                follow(host)
                return host
            } catch {
                opening = nil
                throw error
            }
        }

        private func follow(_ host: PairingHost) {
            guard following == nil else { return }
            following = Task { [weak self, network] in
                await withDiscardingTaskGroup { group in
                    group.addTask { [weak self] in
                        while !Task.isCancelled, let ids = await host.nextConnected() { await self?.announce(Set(ids)) }
                    }
                    group.addTask {
                        var known = network.reach()
                        for await reach in network.reaches() where reach != known {
                            known = reach
                            host.reportReachChanged()
                        }
                    }
                }
            }
        }

        private func announce(_ ids: Set<String>) {
            connected = ids
            for watcher in watchers.values { watcher.yield(ids) }
        }
    }
#endif
