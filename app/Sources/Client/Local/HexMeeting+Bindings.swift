import Bindings
import Foundation

extension HexMeeting {
    init(_ value: Bindings.HexMeeting) {
        self.init(
            id: value.id,
            title: value.title,
            timestampMs: Int(value.timestampMs),
            durationMs: Int(value.durationMs),
            status: value.status,
            inProgress: value.inProgress
        )
    }
}
