import Bindings
import Client
import Foundation

extension HexWatchState {
    init(_ value: Bindings.HexWatchState) {
        switch value {
        case .live: self = .live
        case .labsOff: self = .labsOff
        case .waiting: self = .waiting
        }
    }
}

extension HexSyncState {
    init(_ value: Bindings.HexSyncState) {
        self.init(
            watch: value.watch.map(HexWatchState.init), syncing: value.syncing,
            lastSyncedAt: value.lastSyncedAt.map { Date(unixMs: $0) }, failed: Int(value.failed), error: value.error)
    }
}
