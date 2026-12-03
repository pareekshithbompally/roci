import Bindings
import Foundation

extension MeetingSummary {
    init(_ value: Bindings.SummaryRow) {
        self.init(
            overview: value.overview,
            data: value.data,
            createdAt: Date(unixMs: value.createdAt),
            updatedAt: Date(unixMs: value.updatedAt)
        )
    }
}
