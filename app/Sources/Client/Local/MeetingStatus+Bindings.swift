import Bindings
import Foundation

extension MeetingStatus {
    init(_ value: Bindings.MeetingStatus) {
        self.init(
            status: value.status,
            failedStep: value.failedStep,
            error: value.error
        )
    }
}
